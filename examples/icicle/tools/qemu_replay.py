"""Replay the linked firmware on QEMU's Icicle machine without physical I/O."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import select
import shutil
import subprocess
import time

from image import IMAGE, digest, inspect, require
from import_capture import MAX_BYTES, READY, decode
from replay import check_capture, samples_fixture, write_json


class Console:
    def __init__(self, process):
        self.process = process
        self.buffer = b""
        self.capture = bytearray()

    def line(self, timeout=6):
        end = time.monotonic() + timeout
        while b"\n" not in self.buffer:
            require(len(self.buffer) < 64, "UART line exceeds contract")
            fd = self.process.stdout.fileno()
            wait = max(0, end-time.monotonic())
            require(select.select([fd], [], [], wait)[0], "QEMU UART did not answer before deadline")
            chunk = os.read(fd, 4096)
            require(chunk, "QEMU UART closed; see the case's .stderr file")
            self.buffer += chunk
        line, self.buffer = self.buffer.split(b"\n", 1)
        require(len(line) < 64 and len(self.capture)+len(line)+1 <= MAX_BYTES, "UART capture too large")
        self.capture.extend(line+b"\n")
        return line+b"\n"

    def expect(self, line):
        actual = self.line()
        require(line == actual, f"expected UART {line!r}, got {actual!r}")

    def send(self, data):
        self.process.stdin.write(data)
        self.process.stdin.flush()

    def quiet(self, seconds=0.1):
        fd = self.process.stdout.fileno()
        require(not self.buffer and not select.select([fd], [], [], seconds)[0],
                "unexpected residual UART data")


@contextmanager
def cold_boot(argv, output, name):
    with (output / (name+".stderr")).open("xb") as stderr:
        process = subprocess.Popen(argv, cwd=output, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=stderr, bufsize=0)
        console = Console(process)
        try:
            console.expect(READY)
            yield console
        finally:
            (output / (name+".uart")).write_bytes(console.capture)
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)
            process.stdin.close()
            process.stdout.close()


def reject_partial(raw):
    try:
        decode(raw)
    except ValueError:
        pass
    else:
        raise ValueError("incomplete capture accepted")


def begin(console, n):
    header = f"B {n}\n".encode()
    console.send(header)
    console.expect(header)


def sample(console, i, value):
    console.send(f"S {value}\n".encode())
    line = console.line()
    require(line.startswith(f"D {i} {value} ".encode()), f"unexpected data row {line!r}")


def burst(console, samples):
    begin(console, len(samples))
    for i, value in enumerate(samples, 1):
        sample(console, i, value)
    require(console.line().startswith(f"E {len(samples)} ".encode()), "missing final count")
    console.quiet()
    result = check_capture(bytes(console.capture), samples)
    require(0 < result.stack_touched <= 512 and 0 < result.timer_ticks < 30_000_000,
            "board model reported implausible diagnostics")
    return {"rows": len(result.rows), "timer_ticks": result.timer_ticks,
            "guest_stack_paint_bytes": result.stack_touched}


def run(qemu, image, output, data):
    require(os.name == "posix", "use the POSIX QEMU replay path")
    inspect(image)
    version = subprocess.check_output([qemu, "--version"], text=True, timeout=10).splitlines()[0]
    output.mkdir()
    # Keep arbitrary path syntax out of -device's comma-delimited option.
    shutil.copyfile(image, output / "icicle.elf")
    # The generic ELF loader sets reset PCs without HSS or a writable disk.
    # Both harts enter _start; only the U54 obtains the UART. Serial is on
    # inherited pipes only. Each case runs on a new VM, not a warm reset.
    argv = [qemu, "-machine", "microchip-icicle-kit", "-accel", "tcg,thread=single", "-smp", "2",
            "-m", "1537M", "-bios", "none", "-device", "loader,file=icicle.elf,cpu-num=1",
            "-device", f"loader,addr={IMAGE[0]:#x},cpu-num=0", "-display", "none", "-monitor", "none",
            "-serial", "null", "-serial", "stdio", "-nic", "none", "-nodefaults"]
    if data is not None:
        argv.extend(["-L", str(data)])
    cases = {}

    with cold_boot(argv, output, "capacity") as console:
        console.quiet(0.25)
        cases["capacity"] = burst(console, samples_fixture())
    for name, start, sent, error in (
        ("out-of-range", 1, b"S 15000\n", b"ERR frame\n"),
        ("over-count", None, b"B 129\n", b"ERR frame\n"),
        ("sample-timeout", 2, None, b"ERR timeout\n"),
    ):
        with cold_boot(argv, output, name) as console:
            if start is not None:
                begin(console, start)
            if sent is not None:
                console.send(sent)
            else:
                sample(console, 1, 12000)
            console.expect(error)
            console.quiet()
            reject_partial(bytes(console.capture))
            cases[name] = {"rows": 0, "error": error.decode().strip()}
    with cold_boot(argv, output, "interrupted") as console:
        begin(console, 2)
        sample(console, 1, 12000)
        console.quiet()
        reject_partial(bytes(console.capture))
        cases["interrupted"] = {"rows": 0, "error": "discarded partial capture"}
    with cold_boot(argv, output, "new-vm-after-interruption") as console:
        cases["new-vm-after-interruption"] = burst(console, samples_fixture()[:8])

    total = sum(x["rows"] for x in cases.values())
    write_json(output / "qemu.json", {"version": version, "mode": "QEMU Icicle SoC model, cold boots only",
                                     "elf_sha256": digest(image), "cases": cases,
                                     "matched_interval_rows": total})
    print(f"{len(cases)} QEMU cold-boot cases; {total} exact interval rows")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--qemu", type=Path, required=True)
    args.add_argument("--data", type=Path, help="optional QEMU data directory")
    args.add_argument("--elf", type=Path, required=True)
    args.add_argument("--out", type=Path, required=True, help="new receipt directory")
    opts = args.parse_args()
    run(opts.qemu.resolve(), opts.elf.resolve(), opts.out.resolve(), opts.data.resolve() if opts.data else None)
