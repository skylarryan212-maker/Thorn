"""Pair native build profiles and resident check modes on real project edits.

Time runs do not sample memory. Separate memory runs sample the sum of RSS in
the compiler's process tree, including the C compiler/linker. Those samples can
miss short peaks and count shared pages more than once.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import random
import shutil
import statistics
import subprocess
import tempfile
import threading
import time

import psutil

from verify import DEV_OUTPUT, ROOT, Session, cli, loopback

STAGES = ("cold", "no-op", "leaf", "api")
WORKLOADS = ("laps", "pitwall", "bridge")


def change(folder, name, old, new):
    path = folder / name
    text = path.read_bytes()
    assert old.encode() in text, (path, old)
    path.write_bytes(text.replace(old.encode(), new.encode()))


def update(name, stage, folder, thorn, env):
    if stage == "leaf":
        if name == "laps":
            change(folder, "src/timing.th", "if parts.len!=3", "if parts.len<3||parts.len>3")
        if name == "pitwall":
            change(folder, "src/app.th", "if ms<=0||!car", "if ms<1||!car")
        if name == "bridge":
            change(folder, "vendor/units/src/lib.th", "ms/1000.0", "float(ms)/1000.0")
    elif stage == "api":
        if name == "laps":
            change(folder, "src/timing.th", "report(text:str,file:str)", "report(text:str,file:str,minimum:int)")
            change(folder, "src/timing.th", " cars=standings(text)?", ' cars=standings(text)?\n if cars.len<minimum:return Err("few cars")')
            change(folder, "src/main.th", "path.name(p))", "path.name(p),0)")
            change(folder, "tests/timing.th", 'report(s,"laps.csv")', 'report(s,"laps.csv",0)')
        if name == "pitwall":
            change(folder, "src/app.th", "route(r:http.Request)", "route(r:http.Request,minimum:int)")
            change(folder, "src/app.th", "_body(text:str)", "_body(text:str,minimum:int)")
            change(folder, "src/app.th", "if ms<1||!car", "if ms<minimum||!car")
            change(folder, "src/app.th", "_body(r.body)", "_body(r.body,minimum)")
            change(folder, "src/main.th", "http.serve_one(app.route)", "http.serve_one({app.route(_,1)})")
            change(folder, "tests/routes.th", ',"")).status', ',""),1).status')
            change(folder, "tests/routes.th", ',"{}")).status', ',"{}"),1).status')
        if name == "bridge":
            change(folder, "vendor/units/src/lib.th", "seconds(ms:int)=float(ms)/1000.0",
                   "seconds(ms:int,scale:int)=float(ms)/float(scale)")
            change(folder, "src/main.th", "units.seconds(71425)", "units.seconds(71425,1000)")
            change(folder, "tests/abi.th", "units.seconds(500)", "units.seconds(500,1000)")
    if name == "bridge" and stage in ("leaf", "api"):
        cli(thorn, folder, "lock", env=env)


def result_for(name, folder, dev):
    out = folder / (DEV_OUTPUT if dev else Path("target"))
    exe = out / (name + (".exe" if os.name == "nt" else ""))
    if name == "laps":
        actual = json.loads(cli(exe, folder, "fixtures/laps.csv"))
        assert actual["results"][0]["best_ms"] == 71425
        assert actual["results"][0]["car"] == "Vega"
    if name == "pitwall":
        status, body = loopback(exe, folder, "POST", "/laps", '{"car":"Vega","ms":71425}')
        actual = (status, json.loads(body))
        assert actual == (201, {"car": "Vega", "ms": 71425}), actual
    if name == "bridge":
        actual = cli(exe, folder)
        assert actual == "car: Vega 71.425\n", actual
    return exe.stat().st_size, actual


def peak_sampler(pid, stop, seen):
    root = psutil.Process(pid)
    while not stop.is_set():
        rss = 0
        try:
            for process in [root, *root.children(recursive=True)]:
                try:
                    rss += process.memory_info().rss
                except (psutil.NoSuchProcess, psutil.AccessDenied):
                    pass
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            break
        seen[0] = max(seen[0], rss)
        stop.wait(0.002)


def case(name, mode, number, action, cwd, thorn, memory):
    folder = cwd / "project"
    shutil.copytree(ROOT / "examples" / name, folder, ignore=shutil.ignore_patterns("target"))
    env = {**os.environ, "THORN_CACHE": str(cwd / "thorn-cache")}
    flags = {"release": ["--fresh"], "dev": ["--fresh", "--dev"],
             "fresh": ["--fresh"], "reuse": []}[mode]
    rows = []
    with Session(thorn, folder, *flags, env=env) as session:
        previous = 0
        for stage in STAGES:
            update(name, stage, folder, thorn, env)
            stop, seen = threading.Event(), [0]
            if memory:
                thread = threading.Thread(target=peak_sampler, args=(session.child.pid, stop, seen))
                thread.start()
            a = time.perf_counter_ns()
            try:
                receipt, output = session.request(action, timeout=120)
            finally:
                stop.set()
                if memory:
                    thread.join()
            dur = time.perf_counter_ns() - a
            assert receipt["ok"], (name, mode, stage, output)
            row = {"project": name, "action": action, "stage": stage, "mode": mode,
                   "block": number, "hits": receipt["lexHits"] - previous}
            previous = receipt["lexHits"]
            if memory:
                row["peak_sampled_kib"] = seen[0] // 1024
            else:
                row["wall_ms"] = dur / 1e6
            if action == "build":
                row["exe_bytes"], row["acceptance"] = result_for(name, folder, mode == "dev")
            rows.append(row)
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--thorn", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--trials", type=int, default=7)
    p.add_argument("--ram-trials", type=int, default=3)
    p.add_argument("--check-trials", type=int, default=21)
    args = p.parse_args()
    assert 1 <= args.trials <= 30 and 0 <= args.ram_trials <= 12
    assert 1 <= args.check_trials <= 100
    rng = random.Random(1420)
    rows = []
    thorn = args.thorn.resolve()
    host = {"system": platform.platform(), "cpu": platform.processor(),
            "logical": os.cpu_count(), "prior_cpu_pct": psutil.cpu_percent(1),
            "compiler": os.environ.get("THORN_CC", "auto")}
    if host["compiler"] != "auto":
        host["compiler_version_line"] = subprocess.check_output(
            host["compiler"].split() + ["--version"], encoding="utf-8", timeout=10).splitlines()[0]
    for action, modes, count, memory in [
        ("check", ("fresh", "reuse"), args.check_trials, False),
        ("check", ("fresh", "reuse"), args.ram_trials, True),
        ("build", ("release", "dev"), args.trials, False),
        ("build", ("release", "dev"), args.ram_trials, True),
    ]:
        for n in range(count):
            projects = list(WORKLOADS)
            rng.shuffle(projects)
            for name in projects:
                order = list(modes)
                rng.shuffle(order)
                with tempfile.TemporaryDirectory(prefix="thorn-edit-measure-") as work:
                    pair = []
                    for mode in order:
                        pair += case(name, mode, n, action, Path(work) / mode, thorn, memory)
                    if action == "build":
                        assert [r["acceptance"] for r in pair[:4]] == [r["acceptance"] for r in pair[4:]]
                    rows += pair
            print(action, "rss" if memory else "time", n + 1, "of", count, flush=True)
    args.out.write_text(json.dumps({"host": host, "rows": rows}, indent=2) + "\n", encoding="utf-8")
    for name in WORKLOADS:
        for action in ("check", "build"):
            for phase in STAGES:
                by_mode = {}
                for row in rows:
                    if (row["project"], row["action"], row["stage"]) == (name, action, phase):
                        by_mode.setdefault(row["mode"], []).append(row)
                print(name, action, phase, {mode: {
                    k: round(statistics.median(r[k] for r in group if k in r), 3)
                    for k in ("wall_ms", "peak_sampled_kib", "exe_bytes", "hits")
                    if any(k in r for r in group)
                } for mode, group in by_mode.items()})


if __name__ == "__main__":
    main()
