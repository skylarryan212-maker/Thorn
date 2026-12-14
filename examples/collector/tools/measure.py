"""Compare trace versus quiet on one Windows host, with the same checked replay."""
import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import platform
import random
import sqlite3
import statistics
import subprocess
import time
from contextlib import closing

from trace_to_input import need
from verify import application, command, result_json


class Memory(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (item, ctypes.c_size_t) for item in ("peak_ws", "ws", "peak_paged", "paged",
                                             "peak_nonpaged", "nonpaged", "commit", "peak_commit")
    ]


class Counters:
    def __init__(self):
        need(os.name == "nt" and 0 < (os.cpu_count() or 0) <= 64,
             "this receipt tool supports Windows with one processor group")
        self.memory = ctypes.WinDLL("psapi.dll", use_last_error=True).GetProcessMemoryInfo
        self.memory.argtypes = [wintypes.HANDLE, ctypes.POINTER(Memory), wintypes.DWORD]
        self.memory.restype = wintypes.BOOL
        self.times = ctypes.WinDLL("kernel32.dll", use_last_error=True).GetSystemTimes
        self.times.argtypes = [ctypes.POINTER(wintypes.FILETIME)]*3
        self.times.restype = wintypes.BOOL
        self.process_times = ctypes.WinDLL("kernel32.dll", use_last_error=True).GetProcessTimes
        self.process_times.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)]*4
        self.process_times.restype = wintypes.BOOL

    @staticmethod
    def ticks(f):
        return (f.dwHighDateTime << 32)+f.dwLowDateTime

    def load(self):
        def totals():
            idle, kernel, user = [wintypes.FILETIME() for _ in range(3)]
            if not self.times(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user)):
                raise ctypes.WinError(ctypes.get_last_error())
            return tuple(self.ticks(f) for f in (idle, kernel, user))
        before = totals()
        time.sleep(.2)
        idle, kernel, user = (b-a for a, b in zip(before, totals(), strict=True))
        duration = kernel+user  # Kernel includes idle in GetSystemTimes.
        need(0 <= idle <= duration and duration > 0, "invalid system time counters")
        return round(100*(duration-idle)/duration, 3)

    def peak(self, process):
        state = Memory()
        state.cb = ctypes.sizeof(state)
        if not self.memory(int(process._handle), ctypes.byref(state), state.cb):
            raise ctypes.WinError(ctypes.get_last_error())
        need(state.peak_ws > 0, "working set counters unavailable")
        return state.peak_ws

    def cpu_ms(self, process):
        start, end, kernel, user = [wintypes.FILETIME() for _ in range(4)]
        if not self.process_times(int(process._handle), ctypes.byref(start), ctypes.byref(end),
                                  ctypes.byref(kernel), ctypes.byref(user)):
            raise ctypes.WinError(ctypes.get_last_error())
        return (self.ticks(kernel)+self.ticks(user))/10000.0


def samples(path, values):
    path.write_bytes(b"".join(f"sample {n}\n".encode() for n in values)+f"end {len(values)}\n".encode())


def actual_deadline(app, root):
    data = root / "deadline.txt"
    samples(data, [12000]*65536)
    db = "deadline.db"
    command(root, [app, "init", db])
    p = subprocess.run([app, "ingest", db, "live", data.name, "524288", "1", "live", "quiet"],
                       cwd=root, capture_output=True, timeout=30)
    report = result_json(p.stdout)[0]
    need((p.returncode == 1 and report["status"] == "deadline" and report["at_ms"] >= 1)
         or (p.returncode == 0 and report["status"] == "committed"), "unexpected live deadline result")
    got = result_json(command(root, [app, "status", db, "live"]))[0]
    if report["status"] == "deadline":
        need(not got["found"] and got["samples"] == 0, "expired batch reached the ledger")
    return dict(result=report, ledger=got, notes="Windows clock is coarse; observed elapsed gate only")


def measure(thorn, out, count, pairs, cpu_only):
    need(1 <= count <= 65536 and 6 <= pairs <= 30, "use 1..65536 samples and 6..30 pairs")
    metrics = Counters()
    out.mkdir()
    app = application(thorn, out)
    values = [12000+i%257 for i in range(count)]
    samples(out / "bench.txt", values)
    oracle = [(i, val) for i, val in enumerate(values, 1)]
    modes = ("quiet", "trace")
    # Equal order counts for an even number of blocks, but shuffle the
    # order of blocks to avoid a deterministic warm-up preference.
    ordering = [modes if i%2==0 else modes[::-1] for i in range(pairs)]
    random.Random(23).shuffle(ordering)

    def once(label, mode, db):
        sink = out / (label+".jsonl")
        with sink.open("xb") as output:
            begun = time.perf_counter_ns()
            with subprocess.Popen([app, "ingest", db, "batch", "bench.txt", str(count*8), "0", "live", mode],
                                  cwd=out, stdout=output, stderr=subprocess.PIPE) as child:
                try:
                    _, err = child.communicate(timeout=30)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.communicate()
                    raise
                finished = time.perf_counter_ns()
                need(child.returncode == 0, f"measured run failed: {err[-500:]!r}")
                peak = metrics.peak(child)
                cpu = metrics.cpu_ms(child)
        logged = result_json(sink.read_bytes())
        need(logged[-1]["status"] == "committed" and logged[-1]["staged"] == count
             and len(logged) == (count+3 if mode=="trace" else 1), "bad measured output")
        with closing(sqlite3.connect(out / db)) as handle:
            need(handle.execute("SELECT seq,ms FROM samples ORDER BY seq").fetchall() == oracle,
                 "the measured modes did different work")
        return dict(mode=mode, wall_ms=round((finished-begun)/1e6, 6), cpu_ms=cpu,
                    working_set_bytes=peak, stdout_bytes=sink.stat().st_size)

    for i, mode in enumerate(modes):
        db = f"warm_{i}.db"
        command(out, [app, "init", db])
        once(f"warm_{i}", mode, db)
    raw = []
    for i, order in enumerate(ordering):
        dbs = {mode: f"{i}_{mode}.db" for mode in order}
        for db in dbs.values():
            command(out, [app, "init", db])
        loads = []
        if cpu_only:
            loads.append(metrics.load())
        else:
            for _ in range(12):
                loads.append(metrics.load())
                if len(loads) >= 2 and max(loads[-2:]) <= 15:
                    break
            else:
                raise ValueError(f"no two quiet samples before pair {i}: {loads}; no timing claim")
        raw.append(dict(block=i, pre_pair_busy_pct=loads, measurements=[
            once(f"{i}_{mode}", mode, dbs[mode]) for mode in order]))

    stats = {mode: dict(
        median_cpu_ms=statistics.median(x["cpu_ms"] for b in raw for x in b["measurements"] if x["mode"]==mode),
        median_ws_bytes=statistics.median(x["working_set_bytes"] for b in raw
                                         for x in b["measurements"] if x["mode"]==mode))
        for mode in modes}
    if not cpu_only:
        for mode in modes:
            stats[mode]["median_wall_ms"] = statistics.median(
                x["wall_ms"] for b in raw for x in b["measurements"] if x["mode"]==mode)

    def paired_ratio(field):
        ratios = []
        for pair in raw:
            m = {x["mode"]: x[field] for x in pair["measurements"]}
            need(min(m.values()) > 0, "process shorter than the measurement resolution; increase --rows")
            ratios.append(m["trace"]/m["quiet"])
        return statistics.median(ratios)
    deadline = actual_deadline(app, out)
    report = dict(host=platform.system()+" "+platform.release()+" "+platform.machine(),
                  cpus=os.cpu_count(), rows=count, storage_bytes=count*8, pairs=pairs,
                  stats=stats, wall_qualified=not cpu_only,
                  trace_over_quiet_cpu_paired_median=paired_ratio("cpu_ms"),
                  live_deadline=deadline, blocks=raw)
    if not cpu_only:
        report["trace_over_quiet_wall_paired_median"] = paired_ratio("wall_ms")
    (out / "measurement.json").write_text(json.dumps(report, sort_keys=True, indent=2)+"\n", encoding="utf8")
    print(json.dumps({k: v for k, v in report.items() if k != "blocks"}, sort_keys=True))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--thorn", type=Path, required=True)
    ap.add_argument("--out", type=Path, help="new scratch directory", required=True)
    ap.add_argument("--rows", type=int, default=8192)
    ap.add_argument("--pairs", type=int, default=10)
    ap.add_argument("--cpu-only", action="store_true", help="measure child CPU/RAM without a quiet-host wall claim")
    opts = ap.parse_args()
    thorn = opts.thorn.resolve()
    if os.name == "nt" and not thorn.is_file():
        thorn = thorn.with_suffix(".exe")
    measure(thorn, opts.out.resolve(), opts.rows, opts.pairs, opts.cpu_only)
