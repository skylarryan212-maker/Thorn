"""CPU/GPU thermal tray verification and paired timing, stdlib only."""
import argparse
import ctypes
import json
import math
import os
import platform
import random
import shlex
import statistics
import struct
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXE = ".exe" if os.name == "nt" else ""
SCENARIOS = [(3, 4), (8, 4), (16, 8), (32, 16), (64, 24), (96, 32), (128, 32)]
WORKERS = (0, 1, 2, 4)


def invoke(args, *, env=None, cwd=ROOT, timeout=90):
    proc = subprocess.run([str(x) for x in args], cwd=cwd, env=env, timeout=timeout,
                          capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.returncode:
        raise RuntimeError(f"{args[0]} exited {proc.returncode}: {proc.stderr}")
    return proc.stdout


def compile_all(opts):
    build = opts.build.resolve()
    build.mkdir(parents=True, exist_ok=True)
    rust = build / f"batch-rust{EXE}"
    cpp = build / f"batch-cpp{EXE}"
    probe = build / ("batch_peak.obj" if EXE else "batch_peak.o")
    tool = ROOT / "tools"
    cc = shlex.split(opts.cc)
    cxx = shlex.split(opts.cxx)
    invoke([opts.thorn.resolve(), "build"])
    invoke([*cc, "-O2", "-c", tool / "batch_peak.c", "-o", probe], timeout=240)
    invoke(["rustc", "--edition=2024", "-C", "opt-level=3", "-C", f"link-arg={probe}",
            tool / "batch_cpu.rs", "-o", rust], timeout=240)
    invoke([*cxx, "-O3", "-std=c++20", "-ffp-contract=off", "-pthread",
            tool / "batch_cpu.cpp", probe, "-o", cpp], timeout=240)
    info = {
        "os": platform.system(),
        "release": platform.release(),
        "arch": platform.machine(),
        "cpu": platform.processor(),
        "logical_cpu_count": os.cpu_count(),
        "rustc": invoke(["rustc", "--version"]).strip(),
        "cc": invoke([*cc, "--version"]).splitlines()[0],
        "cxx": invoke([*cxx, "--version"]).splitlines()[0],
        "thorn_cc": os.environ.get("THORN_CC", "default"),
    }
    return {"thorn": ROOT / "target" / f"heat_grid{EXE}", "rust": rust, "cpp": cpp}, info


def replay(exe, language, path, side, count, steps, rounds, *, dump=False, force_cpu=False):
    env = dict(os.environ)
    if force_cpu:
        env["THORN_NO_GPU"] = "1"
    else:
        env.pop("THORN_NO_GPU", None)
    workers = path if isinstance(path, int) else 4
    if language == "thorn":
        mode = ("serial" if path == 0 else "cpu") if isinstance(path, int) else path
        args = [exe, "batch", mode, side, count, steps, max(1, workers), rounds, 0]
    else:
        args = [exe, side, count, steps, workers, rounds]
    if dump:
        args += ["cells"]
    output = invoke(args, env=env)
    meta, rows, cells = {}, [], []
    for line in output.splitlines():
        tag, *v = line.split()
        if tag == "peer":
            r, ns, total = v
            rows.append({"round": int(r), "ns": int(ns), "sum": float(total)})
        elif tag == "batch":
            r, serial, worker, gpu, error, total = v
            ns = int(serial) + int(worker) + int(gpu)
            rows.append({"round": int(r), "ns": ns, "serial_ns": int(serial),
                         "worker_ns": int(worker), "gpu_ns": int(gpu), "max_cell_error": float(error),
                         "sum": float(total)})
        elif tag == "cell":
            cells.append(float(v[0]))
        elif tag in {"setup_ns", "batch_device_bytes", "host_peak_kib"}:
            meta[tag] = int(v[0])
        elif tag in {"device", "fallback"}:
            meta[tag] = " ".join(v)
        else:
            raise AssertionError(f"unexpected output: {line}")
    require(rows and len(rows) == rounds and meta.get("host_peak_kib", -1) > 0, output)
    require(all(row["round"] == i and row["ns"] > 0 and math.isfinite(row["sum"])
                for i, row in enumerate(rows)), output)
    if path in {"gpu", "compare"}:
        require(meta.get("device", "").startswith("OpenCL ") and meta.get("setup_ns", 0) > 0
                and "fallback" not in meta and meta["batch_device_bytes"] == 8*side*side*count
                and all(row["gpu_ns"] > 0 and row["max_cell_error"] <= 1e-6 for row in rows), output)
    if force_cpu:
        require(path == "auto" and meta.get("fallback", "").startswith("GPU disabled")
                and meta["batch_device_bytes"] == 0 and all(row["gpu_ns"] == 0 for row in rows), output)
    require(not dump or len(cells) == side*side*count*rounds, output)
    return meta, rows, cells


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def binary32(value):
    return struct.unpack("=f", struct.pack("=f", value))[0]


def oracle(side, count, steps, epoch):
    for tray in range(count):
        src = [((i*18731 + (i//side)*103 + i//17 + 73 + tray*307 + epoch*157) % 1024) / 1024
               for i in range(side*side)]
        for _ in range(steps):
            dst = src.copy()
            for y in range(1, side-1):
                for x in range(1, side-1):
                    i = y*side+x
                    x_pair = binary32(src[i-1]+src[i+1])
                    y_pair = binary32(src[i-side]+src[i+side])
                    dst[i] = binary32(binary32(src[i]*0.5) +
                                      binary32(binary32(x_pair+y_pair)*0.125))
            src = dst
        yield from src


def full_control(exes, gpu):
    matches = 0
    for side, count, steps in [(3, 3, 1), (5, 9, 2), (17, 3, 3), (19, 5, 7), (23, 2, 32)]:
        expected = [cell for epoch in range(3) for cell in oracle(side, count, steps, epoch)]
        arms = [(language, path) for language in exes for path in WORKERS]
        arms += [("thorn", "auto")]
        if gpu:
            arms += [("thorn", "gpu")]
        for language, path in arms:
            _, _, cells = replay(exes[language], language, path, side, count, steps, 3,
                                 dump=True, force_cpu=path == "auto")
            for index, (want, got) in enumerate(zip(expected, cells, strict=True)):
                ok = abs(want-got) <= 1e-6 if path == "gpu" else want == got
                require(ok, f"{language} {path} {side=} {count=} {steps=} cell {index}: {got} != {want}")
                matches += 1
    return matches


def cpu_ticks():
    if os.name == "nt":
        counters = (ctypes.c_uint64*3)()
        api = ctypes.windll.kernel32.GetSystemTimes
        if not api(*[ctypes.byref(counters, 8*i) for i in range(3)]):
            raise OSError("GetSystemTimes failed")
        return counters[0], counters[1] + counters[2]
    if platform.system() == "Linux":
        with open("/proc/stat") as stat:
            ticks = [int(x) for x in stat.readline().split()[1:9]]
        return ticks[3] + ticks[4], sum(ticks)
    raise RuntimeError("this runner only samples quiet CPU conditions on Windows or Linux")


def quiet_sample(gpu):
    start_idle, start_total = cpu_ticks()
    time.sleep(0.45)
    end_idle, end_total = cpu_ticks()
    cpu = 100*(1-(end_idle-start_idle)/max(1, end_total-start_total))
    # The recorded physical lane is NVIDIA, not a vendor-agnostic monitor.
    devices = (invoke(["nvidia-smi", "--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"])
               .splitlines() if gpu else [])
    return {"cpu_pct": round(cpu, 2), "gpu_pct": max(map(int, devices)) if devices else None}


def quiet(gpu, limit):
    for _ in range(10):
        sample = quiet_sample(gpu)
        if sample["cpu_pct"] <= limit and (sample["gpu_pct"] or 0) <= limit:
            return sample
        time.sleep(0.65)
    raise RuntimeError(f"machine did not settle below {limit}% CPU/GPU utilization: {sample}")


def timing(exes, opts, record_block):
    arms = [(lang, path) for lang in exes for path in WORKERS]
    if opts.gpu:
        arms += [("thorn", "gpu")]
    randomizer = random.Random(20261214)
    rows, snapshots = [], []
    for side, count in opts.sizes:
        if opts.gpu:
            # Outside measured runs: all cells and both CPU paths on every shape.
            replay(exes["thorn"], "thorn", "compare", side, count, opts.steps, 2)
        for rep in range(opts.blocks):
            rows_at_start = len(rows)
            load = quiet(opts.gpu, opts.quiet_limit)
            snapshots.append({"side": side, "count": count, "block": rep, "before": load})
            randomizer.shuffle(arms)
            sums = {}
            for position, (lang, path) in enumerate(arms):
                meta, runs, _ = replay(exes[lang], lang, path, side, count, opts.steps, opts.rounds+1)
                sums[lang, path] = [v["sum"] for v in runs]
                rows.append({"side": side, "count": count, "steps": opts.steps, "block": rep,
                             "position": position, "language": lang, "path": path, "meta": meta,
                             "runs": runs})
            reference = sums["rust", 0]
            for (lang, path), result in sums.items():
                if path == "gpu":
                    require(all(abs(a-b) <= 1e-6*side*side*count for a, b in zip(reference, result, strict=True)),
                            f"GPU reduction disagrees: {side=} {count=} {rep=}")
                else:
                    require(reference == result, f"{lang} {path} reduction disagrees: {side=} {count=} {rep=}")
            snapshots[-1]["after"] = quiet_sample(opts.gpu)
            # A counter reading after the block can include this run (GPU
            # utilization has a sliding window). Preserve it rather than
            # discarding an otherwise valid paired block.
            record_block(rows[rows_at_start:], snapshots[-1])
    return rows, snapshots


def table(rows):
    groups = {}
    for row in rows:
        groups.setdefault((row["side"], row["count"], row["language"], row["path"]), []).append(row)
    print("side trays language path setup_ms first_ms warm_ms peak_host_KiB device_bytes")
    for (side, count, language, path), runs in groups.items():
        setup = statistics.median(r["meta"].get("setup_ns", 0) for r in runs)/1e6
        first = statistics.median(r["runs"][0]["ns"] for r in runs)/1e6
        warm = statistics.median(v["ns"] for r in runs for v in r["runs"][1:])/1e6
        peak = max(r["meta"]["host_peak_kib"] for r in runs)
        print(f"{side:4} {count:5} {language:8} {str(path):4} {setup:9.4f} {first:9.4f} "
              f"{warm:9.4f} {peak:13} {runs[0]['meta'].get('batch_device_bytes', 0):12}")


def shape(value):
    side, count = map(int, value.split(":"))
    if not (3 <= side <= 256 and 1 <= count <= 512 and side*side*count <= 8388608):
        raise argparse.ArgumentTypeError("sizes must satisfy tray bounds")
    return side, count


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--thorn", type=Path, required=True)
    parser.add_argument("--build", type=Path, required=True, help="disposable peer binary folder")
    parser.add_argument("--cc", default=os.environ.get("THORN_CC", "cc"))
    parser.add_argument("--cxx", default="c++")
    parser.add_argument("--gpu", action="store_true", help="require a physical OpenCL GPU")
    parser.add_argument("--receipt", type=Path, help="write measured data (omitted means verification only)")
    parser.add_argument("--sizes", type=shape, nargs="+", default=SCENARIOS)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--blocks", type=int, default=2)
    parser.add_argument("--steps", type=int, default=32)
    parser.add_argument("--quiet-limit", type=float, default=12.0)
    opts = parser.parse_args()
    if not (1 <= opts.rounds <= 50 and 1 <= opts.blocks <= 8 and 1 <= opts.steps <= 256
            and 0 < opts.quiet_limit <= 25 and len(set(opts.sizes)) == len(opts.sizes)):
        parser.error("invalid round/block/step count, duplicate sizes or too high a load gate")
    if opts.receipt and opts.receipt.exists():
        parser.error("receipt already exists")
    partial = opts.receipt.with_suffix(".partial.jsonl") if opts.receipt else None
    if partial and partial.exists():
        parser.error("partial receipt already exists")
    exes, tools = compile_all(opts)
    matches = full_control(exes, opts.gpu)
    print(f"{matches} binary32 cell comparisons passed (independent Python reference)")
    if opts.receipt:
        context = {
            "protocol": 1,
            "tools": tools,
            "checks": {"oracle_cells": matches},
            "quiet_limit": opts.quiet_limit,
            "revision": invoke(["git", "rev-parse", "HEAD"]).strip(),
            "tree_clean": not invoke(["git", "status", "--porcelain"], cwd=ROOT).strip(),
        }
        with partial.open("x", encoding="utf-8") as checkpoint:
            checkpoint.write(json.dumps(context) + "\n")
            checkpoint.flush()

            def record(rows, load):
                checkpoint.write(json.dumps({"measurements": rows, "load": load}) + "\n")
                checkpoint.flush()

            rows, load = timing(exes, opts, record)
        document = {**context, "measurements": rows, "load": load}
        with opts.receipt.open("x", encoding="utf-8") as file:
            json.dump(document, file, indent=2)
            file.write("\n")
        table(rows)


if __name__ == "__main__":
    main()
