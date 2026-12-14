"""Replay the same image on QEMU's Icicle machine, without a physical device."""
import argparse
import json
import os
from pathlib import Path
import select
import shutil
import socket
import subprocess
import tempfile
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
            require(chunk, "QEMU UART closed; see qemu.stderr")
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

    def take(self):
        raw = bytes(self.capture)
        self.capture.clear()
        return raw


def qmp_open(path, process):
    deadline = time.monotonic()+6
    qmp = socket.socket(socket.AF_UNIX)
    qmp.settimeout(6)
    try:
        while process.poll() is None:
            try:
                qmp.connect(str(path))
                return qmp
            except (FileNotFoundError, ConnectionRefusedError):
                require(time.monotonic() < deadline, "QMP socket did not appear")
                time.sleep(0.025)
        raise ValueError("QEMU terminated before QMP opened; see qemu.stderr")
    except BaseException:
        qmp.close()
        raise


def qmp_read(file):
    line = file.readline(4096)
    require(line.endswith(b"\n"), "QMP closed or returned a long line")
    return json.loads(line)


def qmp_command(connection, file, name):
    connection.sendall(json.dumps({"execute": name, "id": name}).encode()+b"\n")
    for _ in range(32):
        msg = qmp_read(file)
        if msg.get("id") == name:
            require("return" in msg, f"QMP command failed: {msg}")
            return
    raise ValueError(f"QMP result missing: {name}")


def run(qemu, image, output, data):
    require(os.name == "posix" and hasattr(socket, "AF_UNIX"), "use the POSIX QEMU replay path")
    inspect(image)
    version = subprocess.check_output([qemu, "--version"], text=True, timeout=10).splitlines()[0]
    output.mkdir()
    # Keep arbitrary path syntax out of -device's comma-delimited option.
    shutil.copyfile(image, output / "icicle.elf")
    cases = {}

    def finish(console, name, samples=None, error=None):
        console.quiet()
        raw = console.take()
        (output / (name+".uart")).write_bytes(raw)
        if samples is None:
            require(raw.endswith(error), f"{name}: unexpected error response")
            try:
                decode(raw)
            except ValueError:
                pass
            else:
                raise ValueError(f"{name}: incomplete capture accepted")
            cases[name] = {"rows": 0, "error": error.decode().strip()}
        else:
            result = check_capture(raw, samples)
            require(0 < result.stack_touched <= 512 and 0 < result.timer_ticks < 30_000_000,
                    "board model reported implausible diagnostics")
            cases[name] = {"rows": len(result.rows), "timer_ticks": result.timer_ticks,
                           "guest_stack_paint_bytes": result.stack_touched}

    def begin(console, n):
        header = f"B {n}\n".encode()
        console.send(header)
        console.expect(header)

    def burst(console, samples, name):
        begin(console, len(samples))
        for i, value in enumerate(samples, 1):
            console.send(f"S {value}\n".encode())
            line = console.line()
            require(line.startswith(f"D {i} {value} ".encode()), f"unexpected data row {line!r}")
        require(console.line().startswith(f"E {len(samples)} ".encode()), "missing final count")
        finish(console, name, samples)

    with tempfile.TemporaryDirectory(prefix="t22-") as temp, (output / "qemu.stderr").open("xb") as stderr:
        path = Path(temp, "qmp")
        # The generic ELF loader sets reset PCs without HSS or a writable disk.
        # Both harts enter the same _start; only the U54 obtains the UART.
        argv = [qemu, "-machine", "microchip-icicle-kit", "-accel", "tcg,thread=single", "-smp", "2",
                "-m", "1537M", "-bios", "none", "-device", "loader,file=icicle.elf,cpu-num=1",
                "-device", f"loader,addr={IMAGE[0]:#x},cpu-num=0", "-display", "none", "-monitor", "none",
                "-serial", "null", "-serial", "stdio", "-nic", "none", "-nodefaults",
                "-qmp", f"unix:{path},server=on,wait=off"]
        if data is not None:
            argv.extend(["-L", str(data)])
        process = subprocess.Popen(argv, cwd=output, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=stderr, bufsize=0)
        try:
            with qmp_open(path, process) as qmp, qmp.makefile("rb") as channel:
                require("QMP" in qmp_read(channel), "unexpected QMP greeting")
                qmp_command(qmp, channel, "qmp_capabilities")
                console = Console(process)

                def reset():
                    qmp_command(qmp, channel, "system_reset")
                    console.expect(READY)

                console.expect(READY)
                console.quiet(0.25)
                burst(console, samples_fixture(), "capacity")
                reset()
                begin(console, 1)
                console.send(b"S 15000\n")
                console.expect(b"ERR frame\n")
                finish(console, "out-of-range", error=b"ERR frame\n")
                reset()
                console.send(b"B 129\n")
                console.expect(b"ERR frame\n")
                finish(console, "over-count", error=b"ERR frame\n")
                reset()
                begin(console, 2)
                console.send(b"S 12000\n")
                require(console.line().startswith(b"D 1 12000 "), "missing partial sample")
                console.expect(b"ERR timeout\n")
                finish(console, "sample-timeout", error=b"ERR timeout\n")
                reset()
                begin(console, 2)
                console.send(b"S 12000\n")
                require(console.line().startswith(b"D 1 12000 "), "reset fixture lacked staged sample")
                console.quiet()
                inferior = console.take()
                (output / "interrupted-before-reset.uart").write_bytes(inferior)
                try:
                    decode(inferior)
                except ValueError:
                    cases["interrupted-before-reset"] = {"rows": 0, "error": "discarded partial capture"}
                else:
                    raise ValueError("reset fixture accepted an interrupted capture")
                reset()
                burst(console, samples_fixture()[:8], "reboot")
        finally:
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)
            process.stdin.close()
            process.stdout.close()
    total = sum(x["rows"] for x in cases.values())
    write_json(output / "qemu.json", {"version": version, "mode": "QEMU Icicle SoC model; no hardware",
                                     "elf_sha256": digest(image), "cases": cases,
                                     "matched_interval_rows": total})
    print(f"{len(cases)} QEMU cases; {total} exact interval rows")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--qemu", type=Path, required=True)
    args.add_argument("--data", type=Path, help="optional QEMU data directory")
    args.add_argument("--elf", type=Path, required=True)
    args.add_argument("--out", type=Path, required=True, help="new receipt directory")
    opts = args.parse_args()
    run(opts.qemu.resolve(), opts.elf.resolve(), opts.out.resolve(), opts.data.resolve() if opts.data else None)
