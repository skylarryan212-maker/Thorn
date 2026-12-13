"""Compile a real target image and check the resulting RV64IM instructions."""
import argparse
import hashlib
from pathlib import Path
import random
import struct
import subprocess
import sys
import tempfile

from elftools.elf.elffile import ELFFile
from unicorn import (Uc, UC_ARCH_RISCV, UC_MODE_RISCV64, UC_HOOK_CODE,
                     UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE, UC_PROT_READ, UC_PROT_EXEC,
                     UC_PROT_WRITE)
from unicorn.riscv_const import UC_RISCV_REG_SP, UC_RISCV_REG_PC

ROOT = Path(__file__).resolve().parents[1]
FLASH, MAIL, STACK = 0x10000, 0x20000000, 0x20002000
END = STACK + 4096
CAP = 128
MIN, MAX = -(1 << 63), (1 << 63) - 1


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def build(thorn, zig, output, source):
    c = output / "step.c"
    image = output / "sensor.elf"
    subprocess.run([thorn, "emit-c", "--target", "rv64im", source, "-o", c], check=True)
    subprocess.run([*zig, "cc", "-target", "riscv64-freestanding-none",
                    "-mcpu=generic_rv64+m", "-mabi=lp64", "-ffreestanding",
                    "-fno-stack-protector", "-fno-builtin", "-nostdlib", "-Os",
                    "-g0", "-Wl,-T,layout.ld", "-mno-relax", "start.S", "board.c", c,
                    "-o", image], cwd=ROOT, check=True)
    with image.open("rb") as f:
        elf = ELFFile(f)
        require(elf.header.e_entry == FLASH and elf.header.e_machine == "EM_RISCV"
                and elf.elfclass == 64 and elf.little_endian, "target mismatch")
        segments = [s for s in elf.iter_segments() if s.header.p_type == "PT_LOAD"]
        require(len(segments) == 1, "unexpected memory segment")
        h = segments[0].header
        require(h.p_flags == 5 and h.p_vaddr == h.p_paddr == FLASH and
                h.p_memsz == h.p_filesz <= 8192, "expected one RX segment")
        return segments[0].data()


class StackExceeded(RuntimeError):
    pass


def run(code, values, initial, *, declared=None, stack_limit=4096):
    machine = Uc(UC_ARCH_RISCV, UC_MODE_RISCV64)
    machine.mem_map(FLASH, 8192, UC_PROT_READ | UC_PROT_EXEC)
    machine.mem_map(MAIL, 4096, UC_PROT_READ | UC_PROT_WRITE)
    machine.mem_map(STACK, 4096, UC_PROT_READ | UC_PROT_WRITE)
    machine.mem_write(FLASH, code)
    # There is an unmapped guard page between the mailbox and stack.
    count = len(values) if declared is None else declared
    require(len(values) <= CAP, "too many supplied samples for mailbox")
    initial_bytes = struct.pack("<Qqqqq", count, -1, -1, -1, initial)
    inputs = struct.pack(f"<{CAP}q", *values, *([0] * (CAP - len(values))))
    machine.mem_write(MAIL, initial_bytes + inputs + b"\xA5" * (4096 - 40 - len(inputs)))
    low = END
    instructions = 0

    def step(m, address, size, _):
        nonlocal low, instructions
        instructions += 1
        # AUIPC and ADDI at reset establish the stack.
        if address >= FLASH + 8:
            sp = m.reg_read(UC_RISCV_REG_SP)
            require(STACK <= sp <= END and sp % 16 == 0, f"bad SP: {sp:x}")
            if END - sp > stack_limit:
                raise StackExceeded("emulated stack budget exceeded")
            low = min(low, sp)

    def read(m, _, address, size, value, data):
        if MAIL <= address < MAIL + 4096:
            # An invalid count must halt before reading even the first sample.
            valid = (address == MAIL or
                     count <= CAP and MAIL + 32 <= address < MAIL + 40 + 8 * count)
            require(valid and size == 8 and address % 8 == 0,
                    f"unexpected mailbox read at {address:x}")

    def write(m, _, address, size, value, data):
        nonlocal low
        if STACK <= address and address + size <= END:
            if END - address > stack_limit:
                raise StackExceeded("write exceeds emulated stack budget")
            low = min(low, address)
            return
        offset = address - MAIL
        limit = 40 + CAP * 8
        require(8 <= offset and offset + size <= 32 or
                limit <= offset and offset + size <= limit + len(values) * 8,
                f"unexpected write to {address:x}")

    machine.hook_add(UC_HOOK_CODE, step)
    machine.hook_add(UC_HOOK_MEM_READ, read)
    machine.hook_add(UC_HOOK_MEM_WRITE, write)
    machine.emu_start(FLASH, FLASH + 16, count=100000)
    require(machine.reg_read(UC_RISCV_REG_PC) == FLASH + 16, "did not halt in budget")
    data = bytes(machine.mem_read(MAIL, 4096))
    status, done, line = struct.unpack_from("<QQQ", data, 8)
    require(done <= len(values), "invalid completed count")
    offset = 40 + CAP * 8
    result = list(struct.unpack_from(f"<{done}q", data, offset))
    require(data[offset + done * 8:] == b"\xA5" * (4096 - offset - done * 8),
            "output after completed samples changed")
    return status, result, line, END - low, instructions


def reference(values, state):
    result = []
    for sample in values:
        delta = min(4095, max(0, sample)) - state
        if delta < MIN or delta > MAX:
            return 3, result, 4
        state += min(128, max(-128, delta)) // 4
        result.append(state)
    return 1, result, 0


def arithmetic(thorn, zig, output):
    """Run real target code, not the host's C compiler or a TIR interpreter."""
    # Each expected fault must carry the right source line. For conditionals
    # the unselected branch must not run even if it would have trapped.
    def quotient(a, b):
        if a == MIN and b == -1:
            raise OverflowError
        return a // b

    probes = [
        ("a+b", lambda a, b: a + b, 1),
        ("a-b", lambda a, b: a - b, 1),
        ("a*b", lambda a, b: a * b, 1),
        ("a//b", quotient, 1),
        ("a%b", lambda a, b: a % b, 1),
        ("-a", lambda a, b: -a, 1),
        ("a//7+a%7", lambda a, b: a // 7 + a % 7, 1),
        ("b!=0&&a//b>0?1:0", lambda a, b: int(b != 0 and quotient(a, b) > 0), 1),
        ("b==0||a%b==0?1:0", lambda a, b: int(b == 0 or a % b == 0), 1),
        ("a<b?a:b", min, 0),
        ("\n if a>0:return b\n else:return -b", lambda a, b: b if a > 0 else -b, 3),
        ("\n if a>0:\n  if b>0:return a\n  else:return b\n else:a",
         lambda a, b: b if a > 0 and b <= 0 else a, 0),
        ("a>=b?b:a", min, 0),
        ("\n x=a\n x+=b\n x", lambda a, b: a + b, 3),
        ("\n x=a\n x-=b\n x", lambda a, b: a - b, 3),
        ("\n x=a\n x*=b\n x", lambda a, b: a * b, 3),
        ("\n x=a\n x//=b\n x", quotient, 3),
        ("\n x=a\n x%=b\n x", lambda a, b: a % b, 3),
        ("\n if !(b>a):return a\n b", max, 0),
        ("\n if a>b:return 0\n elif a<b:return 1\n 2",
         lambda a, b: 0 if a > b else 1 if a < b else 2, 0),
        ("\n x=a<b\n if x:x=!x\n x?1:0", lambda a, b: 0, 0),
        ("\n if a!=b:return a//b\n b", lambda a, b: quotient(a, b) if a != b else b, 2),
        ("\n if !b:return a\n b-a", lambda a, b: a if b == 0 else b - a, 3),
        ("\n x=b<=0\n x&&b<0?0:x?1:-1", lambda a, b: 0 if b < 0 else 1 if b == 0 else -1, 0),
    ]
    checks = 0
    for i, (expression, oracle, fault) in enumerate(probes):
        case = output / f"arith{i}"
        case.mkdir()
        source = case / "probe.th"
        source.write_text(f"no_alloc step(a:int,b:int):int={expression}\n")
        code = build(thorn, zig, case, source)
        for a in [MIN, -13, -1, 0, 1, 13, MAX]:
            for b in [MIN, -3, -1, 0, 1, 3, MAX]:
                try:
                    expected = oracle(a, b)
                except (ZeroDivisionError, OverflowError):
                    expected = None
                reference_result = ((1, [expected], 0) if expected is not None and MIN <= expected <= MAX
                                    else (3, [], fault))
                actual = run(code, [a], b)[:3]
                require(actual == reference_result,
                        f"{a}, {b}, {expression}: {actual} != {reference_result}")
                checks += 1
    print(f"{checks} RV64IM arithmetic and short-circuit cases passed")


def verify(thorn, zig, output):
    code = build(thorn, zig, output, ROOT / "filter.th")
    rng = random.Random(12)
    samples = [MIN, -1, 4096, MAX, 4095, 4094, 40, 0, 20]
    cases = [([], 0, None), (samples, 512, None), ([0], MIN, None),
             # Commit one valid result, then fault before the next store.
             ([0, 4095, 12], MIN + 1, None),
             ([], 0, CAP + 1), ([], 0, 2**64 - 1)]
    for n in [1, 3, 8, 64, CAP]:
        for initial in [0, 1, 2047, 4095, MAX]:
            cases.append(([rng.randrange(-2048, 8192) for _ in range(n)], initial, None))
    peak = cycles = total = 0
    for values, initial, count in cases:
        status, out, line, stack, executed = run(code, values, initial, declared=count)
        expected = (2, [], 0) if count is not None else reference(values, initial)
        require((status, out, line) == expected, "reference mismatch")
        peak, cycles, total = max(peak, stack), max(cycles, executed), total + len(out)
    # Test the stack monitor separately from the board's count limit. A
    # short stack is an emulator assertion, *not* a target recovery mechanism.
    try:
        run(code, samples, 512, stack_limit=16)
    except StackExceeded:
        pass
    else:
        raise RuntimeError("16-byte stack monitor did not fire")
    print(f"ELF {(output / 'sensor.elf').stat().st_size} B; loadable RX {len(code)} B; "
          f"RX sha256 {hashlib.sha256(code).hexdigest()}")
    print(f"{len(cases)} cases, {total} output samples; observed peak stack {peak} B; "
          f"most instructions {cycles}; capacity, short stack and checked fault paths passed")
    arithmetic(thorn, zig, output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", type=Path, required=True)
    parser.add_argument("--zig", type=Path, help="Zig executable, defaults to python -m ziglang")
    parser.add_argument("--out", type=Path, help="retain the image in a new directory")
    args = parser.parse_args()
    zig = [args.zig.resolve()] if args.zig else [sys.executable, "-m", "ziglang"]
    if args.out:
        args.out.mkdir()
        verify(args.thorn.resolve(), zig, args.out.resolve())
    else:
        with tempfile.TemporaryDirectory() as out:
            verify(args.thorn.resolve(), zig, Path(out))


if __name__ == "__main__":
    main()
