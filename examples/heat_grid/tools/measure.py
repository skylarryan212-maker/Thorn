"""Exercise the real CLI. No GPU or third-party Python packages required by default."""
import argparse
import os
from pathlib import Path
import statistics
import subprocess

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / "target" / ("heat_grid.exe" if os.name == "nt" else "heat_grid")


def run(mode, width, steps, count, *, disable=False):
    env = dict(os.environ)
    if disable:
        env["THORN_NO_GPU"] = "1"
    r = subprocess.run([EXE, mode, str(width), str(steps), str(count)], env=env,
                       cwd=ROOT, capture_output=True, text=True, timeout=90)
    if r.returncode:
        raise RuntimeError(f"{mode} {width} failed: {r.stderr}")
    rows = []
    meta = {}
    for line in r.stdout.splitlines():
        tag, rest = line.split(" ", 1)
        if tag == "run":
            i, host, device, error, sample = rest.split()
            if int(i) != len(rows) or not (0 <= float(error) <= 1e-6 and 0 <= float(sample) <= 1):
                raise RuntimeError(f"bad sample: {line}")
            rows.append((int(host), int(device), float(error), float(sample)))
        else:
            meta[tag] = rest
    if len(rows) != count:
        raise RuntimeError(f"missing rows: {r.stdout}")
    return meta, rows


def fallback():
    a, cpu = run("cpu", 17, 3, 2, disable=True)
    b, auto = run("auto", 17, 3, 2, disable=True)
    if ("gpu" in a or "gpu" in b or "fallback" in a or "GPU disabled" not in b.get("fallback", "")
            or any(row[1] for row in cpu + auto) or any(x[3] != y[3] for x, y in zip(cpu, auto))):
        raise RuntimeError("CPU fallback mismatch")
    for mode in ["gpu", "compare"]:
        try:
            run(mode, 17, 3, 1, disable=True)
        except RuntimeError as e:
            if "GPU disabled" not in str(e):
                raise
        else:
            raise RuntimeError(f"{mode} unexpectedly fell back")
    print("CPU and forced fallback agree; strict GPU and compare reject disabled accelerator")


def measure(widths, steps, rounds):
    device = None
    for width in widths:
        # First call includes deferred JIT/page costs. Only the remaining
        # even number of alternating pairs contributes to the warm medians.
        meta, rows = run("compare", width, steps, rounds + 1)
        if ("fallback" in meta or not meta.get("gpu", "").startswith("OpenCL ") or
                int(meta["device_bytes"]) != 2 * width * width * 4 or
                int(meta["setup_ns"]) <= 0 or any(min(r[:2]) <= 0 for r in rows)):
            raise RuntimeError(f"device, buffer or timer evidence missing: {meta}")
        if device is None:
            device = meta["gpu"]
            print(f"{device}; {steps} steps; {rounds} warm pairs")
            print("side setup_ms first_cpu_us first_gpu_us cpu_us gpu_us cpu/gpu GPU_wins "
                  "max_abs_error device_bytes peak_host_KiB")
        if device != meta["gpu"]:
            raise RuntimeError("GPU changed during test")
        host, gpu = [statistics.median(r[j] for r in rows[1:]) for j in range(2)]
        wins = sum(r[1] < r[0] for r in rows[1:])
        print(f"{width} {int(meta['setup_ns'])/1e6:.3f} {rows[0][0]/1e3:.2f} {rows[0][1]/1e3:.2f} "
              f"{host/1e3:.2f} {gpu/1e3:.2f} {host/gpu:.3f} {wins}/{rounds} "
              f"{max(r[2] for r in rows):.6g} {meta['device_bytes']} {meta['host_peak_kib']}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--thorn", required=True, type=Path, help="path to the compiler")
    parser.add_argument("--gpu", action="store_true", help="require a real OpenCL GPU")
    parser.add_argument("--widths", nargs="+", type=int, default=[16, 32, 64, 96, 128, 192, 256, 512, 1024])
    parser.add_argument("--steps", type=int, default=32)
    parser.add_argument("--rounds", type=int, default=8)
    opts = parser.parse_args()
    if opts.rounds not in range(2, 51, 2):
        parser.error("choose an even number of warm pairs, 2..50")
    for cmd in [["check", "--library"], ["test"], ["build"]]:
        subprocess.run([opts.thorn.resolve(), *cmd], cwd=ROOT, check=True)
    fallback()
    if opts.gpu:
        # Also force odd parity and a size not divisible by a warp size.
        meta, _ = run("compare", 17, 3, 1)
        if int(meta["device_bytes"]) != 2 * 17**2 * 4:
            raise RuntimeError("odd-grid check did not use the GPU")
        measure(opts.widths, opts.steps, opts.rounds)


if __name__ == "__main__":
    main()
