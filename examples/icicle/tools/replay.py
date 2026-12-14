"""Execute the linked RV64 image with deterministic timer/UART fixtures."""
import argparse
from collections import deque
import json
from pathlib import Path
import random
import struct

from unicorn import (Uc, UC_ARCH_RISCV, UC_HOOK_CODE, UC_HOOK_MEM_WRITE, UC_MODE_RISCV64,
                     UC_PROT_EXEC, UC_PROT_READ, UC_PROT_WRITE, __version__ as unicorn_version)
from unicorn.riscv_const import UC_RISCV_REG_A0, UC_RISCV_REG_PC, UC_RISCV_REG_SP

from image import IMAGE, STACK, STATE, digest, monitor, require
from import_capture import FIRST_MS, LAST_MS, MAX_SAMPLES, READY, decode, reference

UART, CLINT = 0x20100000, 0x0200B000
PAGE, MASK = 4096, (1 << 64) - 1
MARKER = 0x5a
INSTRUCTIONS = 2_000_000


def write_json(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as f:
        json.dump(value, f, sort_keys=True, indent=2)
        f.write("\n")


def request(samples):
    return f"B {len(samples)}\n".encode() + b"".join(f"S {x}\n".encode() for x in samples)


def samples_fixture():
    rng = random.Random(22)
    front = [10000, 14095, 12047, 12048, 12049, 10001, 14094, 12046]
    return front + [rng.randint(FIRST_MS, LAST_MS) for _ in range(MAX_SAMPLES-len(front))]


def check_capture(data, samples):
    result = decode(data)
    expected = tuple((i, raw, filtered) for i, (raw, filtered) in
                     enumerate(zip(samples, reference(samples), strict=True), 1))
    require(result.rows == expected, "capture does not match exact input/reference rows")
    return result


class Replay:
    def __init__(self, image, layout):
        _, segments, self.symbols = monitor(image, layout)
        self.m = Uc(UC_ARCH_RISCV, UC_MODE_RISCV64)
        self.m.mem_map(IMAGE[0], IMAGE[1]-IMAGE[0], UC_PROT_READ | UC_PROT_EXEC)
        self.m.mem_map(STATE[0], STATE[1]-STATE[0], UC_PROT_READ | UC_PROT_WRITE)
        self.m.mem_map(STACK[0], STACK[1]-STACK[0], UC_PROT_READ | UC_PROT_WRITE)
        for address, data in segments:
            if data:
                self.m.mem_write(address, data)
        self.m.mem_write(STATE[0], b"\xa5"*PAGE)
        self.m.mem_write(STACK[0], b"\xa5"*PAGE)
        self.m.mmio_map(UART, PAGE, self.uart_read, None, self.uart_write, None)
        self.m.mmio_map(CLINT, PAGE, self.timer_read, None, None, None)
        self.m.hook_add(UC_HOOK_CODE, self.instruction)
        self.m.hook_add(UC_HOOK_MEM_WRITE, self.memory_write)

    def boot(self, data=b"", *, hart=1, tick=0, step=1, rx_error_after=None,
             tx_stuck_after=None):
        # The guest startup is responsible for its RAM. This explicitly
        # preserves even dirty stack/BSS on the second boot in the fixture.
        # Unicorn exposes a single hart with read-only mhartid=0. Park that
        # hart from _start; for U54 tests start just after the one CSR read.
        entry = "thorn22_hart_entry" if hart else "_start"
        self.m.reg_write(UC_RISCV_REG_PC, self.symbols[entry])
        self.m.reg_write(UC_RISCV_REG_A0, hart)
        self.start_tick = self.tick = tick
        self.tick_at_begin = None
        self.step = step
        self.rx_error_after = rx_error_after
        self.tx_stuck_after = tx_stuck_after
        self.input = deque(data)
        self.output = bytearray()
        self.uart = {}
        self.received = self.instructions = self.timer_reads = 0
        self.started = self.halted = False
        self.min_sp = self.min_write = STACK[1]

    def instruction(self, m, address, size, data):
        self.instructions += 1
        if address == self.symbols["thorn22_halt"]:
            self.halted = True
            m.emu_stop()  # Do not let a host watchdog masquerade as a guest halt.
        if address == self.symbols["board_main"] and not self.started:
            self.started = True
            bss = self.symbols["__bss_end"]-self.symbols["__bss_start"]
            require(bytes(m.mem_read(self.symbols["__bss_start"], bss)) == b"\0"*bss,
                    "startup did not clear BSS")
            require(bytes(m.mem_read(STACK[0], PAGE)) == bytes([MARKER])*PAGE,
                    "startup did not paint the complete reserved stack")
        if self.started:
            sp = m.reg_read(UC_RISCV_REG_SP)
            require(STACK[0] <= sp <= STACK[1] and sp % 16 == 0, "SP escaped stack/ABI")
            self.min_sp = min(self.min_sp, sp)

    def memory_write(self, m, access, address, size, value, data):
        if STACK[0] <= address < address+size <= STACK[1]:
            if self.started:  # Exclude the startup paint, but track every runtime write.
                self.min_write = min(self.min_write, address)
                require(address >= m.reg_read(UC_RISCV_REG_SP), "write below current SP")
        else:
            require(STATE[0] <= address < address+size <= STATE[1]
                    or UART <= address < address+size <= UART+PAGE, "write outside allowed RAM/UART")

    def timer_read(self, m, offset, size, data):
        require(size == 4 and offset in (0xff8, 0xffc), "bad timer access")
        reading = (self.tick >> (32 if offset == 0xffc else 0)) & 0xffffffff
        # Move the timer between high/low/high reads to exercise rollover.
        self.tick = (self.tick+1) & MASK
        self.timer_reads += 1
        return reading

    def uart_read(self, m, offset, size, data):
        require(size == 1 and offset in (0, 20), "bad UART read")
        if offset == 20:
            self.tick = (self.tick+self.step) & MASK
            error = 2 if self.rx_error_after is not None and self.received >= self.rx_error_after else 0
            ready = self.tx_stuck_after is None or len(self.output) < self.tx_stuck_after
            return (32 if ready else 0) | error | bool(self.input)
        require(self.input and not self.uart[3] & 0x80, "UART data read without RX ready")
        self.received += 1
        return self.input.popleft()

    def uart_write(self, m, offset, size, value, data):
        require(size == 1 and offset in (0, 4, 8, 12, 16), "bad UART write")
        index = offset // 4
        if index == 0 and not self.uart[3] & 0x80:
            require(self.tx_stuck_after is None or len(self.output) < self.tx_stuck_after,
                    "write without TX ready")
            require(len(self.output) < 16*1024, "oversized emulator transcript")
            self.output.append(value)
            if value == 10 and self.output.count(b"\n") == 2 and self.output[len(READY):].startswith(b"B "):
                self.tick_at_begin = self.tick
        else:
            self.uart[index] = value

    def advance(self, budget=INSTRUCTIONS):
        require(not self.halted, "halted guest must be reset")
        self.m.emu_start(self.m.reg_read(UC_RISCV_REG_PC), 0, timeout=8_000_000, count=budget)

    def word(self, name):
        return struct.unpack("<Q", bytes(self.m.mem_read(self.symbols[name], 8)))[0]

    def result(self, status, *, detail=None):
        require(self.halted and self.word("proof_status") == status,
                f"unexpected guest result: halted={self.halted} status={self.word('proof_status')}")
        reported = self.word("proof_detail")
        if detail is not None:
            require(reported == detail, f"unexpected status detail {reported}")
        return {"status": status, "detail": reported, "rx_bytes": self.received,
                "instructions": self.instructions, "sp_depth_bytes": STACK[1]-self.min_sp,
                "write_depth_bytes": STACK[1]-self.min_write,
                "timer_reads": self.timer_reads, "clock_wrapped": self.tick < self.start_tick}


def run(image, layout, out):
    out.mkdir()
    replay = Replay(image, layout)
    cases = {}

    # Reuse the same VM for warm restart: an error dirties both words and
    # then the next successful boot must clear them without a host RAM reset.
    for name, sent, status, end, options, detail in (
        ("out-of-range", b"B 1\nS 14100\n", 3, b"ERR frame\n", {}, 14100),
        ("zero-count", b"B 0\n", 3, b"ERR frame\n", {}, 0),
        ("over-count", b"B 129\n", 3, b"ERR frame\n", {}, 129),
        ("overlong-line", b"B " + b"2"*25 + b"\n", 3, b"ERR frame\n", {}, 24),
        ("wrong-field", b"B 1\nT 12000\n", 3, b"ERR frame\n", {}, 0),
        ("partial-first-frame", b"B ", 4, b"ERR timeout\n", {"step": 10000}, 0),
        ("missing-sample", b"B 2\nS 12000\n", 4, b"ERR timeout\n", {"step": 10000}, 0),
        ("total-session-timeout", request([12000]*MAX_SAMPLES), 4, b"ERR timeout\n",
         {"step": 16000}, 0),
        ("rx-overrun", b"B 1\nS 12000\n", 5, b"ERR uart\n", {"rx_error_after": 5}, 2),
        ("rx-overrun-during-tx", b"B 1\nS 12000\n", 5, b"ERR uart\n", {"rx_error_after": 4}, 0),
        ("tx-stall-after-begin", b"B 1\nS 12000\n", 6, None, {"tx_stuck_after": 21,
                                                               "step": 10000}, 0),
    ):
        replay.boot(sent, **options)
        replay.advance()
        cases[name] = replay.result(status, detail=detail)
        raw = bytes(replay.output)
        if status != 6:
            require(raw.startswith(READY) and raw.endswith(end), f"{name}: unexpected error transcript")
        else:
            require(raw.startswith(READY + b"B 1\nD 1 ") and len(raw) == options["tx_stuck_after"],
                    "wrong transcript on stuck TX")
        require(b"\nE " not in raw, f"{name}: partial capture marked complete")
        try:
            decode(raw)
        except ValueError:
            pass
        else:
            raise ValueError(f"{name}: partial capture was accepted")
        (out / (name+".uart")).write_bytes(raw)

    for name, samples, opts in (
        ("single", [10000], {}),
        ("counter-wrap", samples_fixture()[:8], {"tick": MASK-125}),
        ("capacity", samples_fixture(), {}),
        ("idle-before-begin", [12050, 12046], {}),
    ):
        sent = request(samples)
        replay.boot(b"" if name == "idle-before-begin" else sent, **opts)
        if name == "idle-before-begin":
            before = replay.instructions
            replay.advance(15000)
            require(not replay.halted and replay.instructions-before == 15000
                    and replay.word("proof_status") == 1 and bytes(replay.output) == READY,
                    "guest did not remain ready through an idle window")
            replay.input.extend(sent)
        replay.advance()
        raw = bytes(replay.output)
        outcome = replay.result(2, detail=0)
        result = check_capture(raw, samples)
        if name == "single":
            # A complete one-row body can end cleanly at LF and still be
            # missing its footer. Report incompleteness, not a bad banner.
            try:
                decode(b"".join(raw.splitlines(keepends=True)[:-1]))
            except ValueError as error:
                require(str(error) == "capture lacks a complete begin/end pair",
                        "truncated one-row capture reported the wrong error")
            else:
                raise ValueError("truncated one-row capture was accepted")
        require(0 < result.stack_touched <= outcome["write_depth_bytes"]
                <= outcome["sp_depth_bytes"] <= 512, f"{name}: stack outside proof budget")
        require(0 < result.timer_ticks < 30_000_000 and
                (name != "counter-wrap" or replay.tick < replay.tick_at_begin),
                "unproven or invalid elapsed timer")
        cases[name] = dict(outcome, rows=len(result.rows), elapsed_ticks=result.timer_ticks,
                           guest_stack_paint_bytes=result.stack_touched)
        (out / (name+".uart")).write_bytes(raw)

    replay.boot(hart=0)
    replay.advance(20)
    require(replay.halted and not replay.output and not replay.started and not replay.uart
            and replay.word("proof_status") == 2, "non-owner hart modified board state")
    cases["non-owner-hart"] = {"instructions": replay.instructions, "uart_bytes": 0}
    total = sum(x.get("rows", 0) for x in cases.values())
    report = {"mode": "RV64 instruction execution, deterministic Python MMIO fixture",
              "unicorn": unicorn_version, "elf_sha256": digest(image), "cases": cases,
              "matched_interval_rows": total}
    write_json(out / "replay.json", report)
    print(f"{len(cases)} instruction cases; {total} exact interval rows")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--elf", required=True, type=Path)
    args.add_argument("--layout", type=Path, help="matching layout.json, default beside the ELF")
    args.add_argument("--out", required=True, type=Path, help="new receipt directory")
    opts = args.parse_args()
    run(opts.elf, opts.layout or opts.elf.with_name("layout.json"), opts.out)
