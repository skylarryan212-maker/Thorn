"""Numerical references, overload controls and paced timing; Python stdlib only."""
import argparse
import math
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / "target" / ("realtime.exe" if os.name == "nt" else "realtime")


def run(mode, count, *, pace="fast", budget=0, dump=False, data=""):
    cmd = [str(EXE), mode, str(count), pace, str(budget)]
    if dump:
        cmd.append("dump")
    peak = 0
    if pace == "paced":
        # No dump here: stdout fits in a pipe. Linux VmHWM belongs to the
        # executable, unlike a Python parent's inherited high-water mark.
        with subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as p:
            status = Path(f"/proc/{p.pid}/status")
            while p.poll() is None:
                if sys.platform.startswith("linux"):
                    try:
                        match = re.search(r"VmHWM:\s*(\d+)", status.read_text())
                    except (FileNotFoundError, ProcessLookupError):
                        match = None
                    if match:
                        peak = max(peak, int(match[1]))
                time.sleep(0.05)
            out, err = p.communicate()
            if p.returncode:
                raise RuntimeError(err)
    else:
        result = subprocess.run(cmd, capture_output=True, input=data, text=True, check=True)
        out, err = result.stdout, result.stderr
    audit = re.fullmatch(r"thorn no_alloc: calls=(\d+) allocation_attempts=(\d+) outside_requests=(\d+)", err.strip())
    if not audit or int(audit[1]) != count or int(audit[2]) or not int(audit[3]):
        raise RuntimeError(f"audit missing or unexpected: {err}")
    header, summary, *payload = out.splitlines()
    stats = [int(x) for x in header.split()[1:]]
    if not header.startswith("ns ") or len(stats) != 7 or stats[0] != count:
        raise RuntimeError(f"malformed timing: {header}")
    if pace == "paced":
        print(mode, header, f"sampled_VmHWM_KiB={peak or 'n/a'}", err.strip())
    return stats, [float(x) for x in summary.split()], [float(x) for row in payload for x in row.split()]


def sim_reference(n):
    x = [0.0] * 258
    v = [0.0] * 258
    x[129] = 1.0
    for _ in range(n):
        # Independent out-of-place update, spring forces from edge differences.
        spring = [400 * (right - left) for left, right in zip(x, x[1:])]
        v = [0.0] + [v[j] + (spring[j] - spring[j - 1] - 0.4 * v[j]) / 500
                     for j in range(1, 257)] + [0.0]
        x = [a + b / 500 for a, b in zip(x, v)]
    return [a for pair in zip(x, v) for a in pair]


def as_f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


def audio_reference(samples):
    last = high = low = 0.0
    for s in samples:
        x = as_f32(s)
        high = 0.995 * high + (x - last)
        low = 0.82 * low + 0.18 * high
        last = x
        yield as_f32(1.5 * low / (1.0 + abs(1.5 * low)))


def compare(name, actual, expected, tolerance):
    if len(actual) != len(expected) or not all(map(math.isfinite, actual)):
        raise RuntimeError(f"{name}: wrong shape or non-finite output")
    error = max(abs(a - b) for a, b in zip(actual, expected))
    if error > tolerance:
        raise RuntimeError(f"{name}: {error} exceeds {tolerance}")
    print(f"{name}: {len(actual)} values, max absolute error={error:.6g}")


def verify():
    for steps in [1, 137, 2000]:
        _, _, actual = run("sim", steps, dump=True)
        compare(f"simulation after {steps} steps", actual, sim_reference(steps), 1e-10)
    source = [math.sin(i / 13) + (i % 17 - 8) / 15 for i in range(128 * 60)]
    _, _, actual = run("pcm", 60, dump=True, data=" ".join(map(str, source)))
    compare("audio", actual, list(audio_reference(source)), 2e-7)
    stats, _, muted = run("audio", 16, dump=True, budget=1)
    if stats[-2:] != [16, 0] or len(muted) != 2048 or any(muted):
        raise RuntimeError("1 ns audio budget did not silence every late block")
    stats, _, stepped = run("sim", 16, dump=True, budget=1)
    if stats[-2:] != [16, 0]:
        raise RuntimeError("1 ns simulation budget did not count all misses")
    compare("over-budget simulation", stepped, sim_reference(16), 1e-10)
    print("1 ns controls: 16/16 misses each, silence or exactly one tick per block")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--thorn", type=Path, required=True, help="path to the Thorn compiler")
    parser.add_argument("--blocks", type=int, default=1000)
    parser.add_argument("--verify-only", action="store_true")
    opts = parser.parse_args()
    compiler = opts.thorn.resolve()
    env = dict(os.environ)
    env["THORN_CC"] = env.get("THORN_CC", "gcc") + " -DTHORN_ALLOC_AUDIT"
    for args in [["check", "--library"], ["test"], ["build"]]:
        subprocess.run([compiler, *args], cwd=ROOT, env=env, check=True)
    verify()
    if not opts.verify_only:
        for mode in ["sim", "audio"]:
            run(mode, opts.blocks, pace="paced")


if __name__ == "__main__":
    main()
