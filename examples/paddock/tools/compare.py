"""Matched HTTPS telemetry replay for an isolated Linux candidate, not a ranking."""
import argparse
import concurrent.futures
import ctypes
import contextlib
import json
import math
import os
from pathlib import Path
import select
import sqlite3
import statistics
import subprocess
import tempfile
import threading
import time

from support import (call, connect, context, init, proxy, service, trial_port)

ROWS = 64
CLIENTS = 4


def fixtures(team, variation=0):
    rows = [(lap, (80000 if team == "red" else 85000) - 3 * lap)
            for lap in range(1, ROWS + 1)]
    rows[5] = (6, 70420 if team == "red" else 71290)
    # Rotate nonwinning times, keeping the winning and final lap invariant
    # under every valid interleaving of the two writers in each team.
    return [(lap, ms + (variation if lap not in (6, ROWS) else 0)) for lap, ms in rows]


def trace(team, variation=0):
    rows = fixtures(team, variation)
    body = "".join(f"{lap},{ms}\n" for lap, ms in rows).encode()
    write = ("/v1/laps", body, {"stored": ROWS})
    best = ("/v1/best", None, dict(zip(("lap", "ms"), min(rows, key=lambda x: x[1]))))
    latest = ("/v2/latest", None, dict(zip(("lap", "ms"), rows[-1])))
    return [write, best, latest, best, latest, best, latest, best]


def rss(pid):
    for row in Path(f"/proc/{pid}/status").read_text().splitlines():
        if row.startswith("VmHWM:"):
            return int(row.split()[1])
    raise RuntimeError("no service RSS available")


@contextlib.contextmanager
def rust_server(peer, run, count):
    child = subprocess.Popen([peer, str(trial_port(run) or 0), str(count)],
                             cwd=run, stdout=subprocess.PIPE, text=True)
    try:
        assert select.select([child.stdout], [], [], 5)[0] and child.stdout.readline() == "ready\n"
        yield child
        assert child.wait(timeout=12) == 0
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()


def check(conn, item, status=200):
    path, body, expected = item
    actual, wire = call(conn, path, body)
    assert actual == status and json.loads(wire) == expected, (path, actual, wire)


def replay(name, binary, peer, root, pki, cycles):
    init(binary, root)
    n = CLIENTS * cycles * 8
    # Two preflights of four, one warm-up per connection, and a final health
    # round trip (the peer stops on its exact request count after all joins).
    serving = service(binary, root) if name == "thorn" else rust_server(peer, root, 8 + CLIENTS + n + 1)
    with serving as proc, proxy(root, pki) as port:
        profiles = {actor: context(pki, actor) for actor in ("red", "blue", "ops")}
        for actor in ("red", "blue"):
            script = trace(actor)
            with contextlib.closing(connect(port, profiles[actor])) as conn:
                check(conn, script[0])
                check(conn, ("/v1/laps", b"1,20000\nbad\n", {}), 400)
                check(conn, script[1])
                check(conn, script[2])
        barrier = threading.Barrier(CLIENTS + 1, timeout=10)
        def client(index):
            actor = ("red", "blue")[index % 2]
            traces = [trace(actor, v) for v in (0, 1)]
            with contextlib.closing(connect(port, profiles[actor])) as conn:
                check(conn, traces[0][1])
                samples = []
                barrier.wait()
                for i in range(cycles * 8):
                    item = traces[(i // 8) % 2][(i + 2 * index) % 8]
                    start = time.perf_counter_ns()
                    check(conn, item)
                    samples.append(time.perf_counter_ns() - start)
                return samples
        with concurrent.futures.ThreadPoolExecutor(max_workers=CLIENTS) as pool:
            jobs = [pool.submit(client, i) for i in range(CLIENTS)]
            barrier.wait()
            start = time.perf_counter_ns()
            blocks = [job.result() for job in jobs]
            elapsed = (time.perf_counter_ns() - start) / 1e9
        samples = sorted(t for block in blocks for t in block)
        assert len(samples) == n
        result = {"backend": name, "requests": n, "seconds": round(elapsed, 4),
                  "requests_s": round(n / elapsed, 1), "peak_kib": rss(proc.pid)}
        for p in (50, 95, 99):
            result[f"p{p}_ms"] = round(samples[math.ceil(p * n / 100) - 1] / 1e6, 3)
        with contextlib.closing(connect(port, profiles["ops"])) as conn:
            if name == "thorn":
                status, wire = call(conn, "/metrics")
                assert status == 200
                info = json.loads(wire)
                assert info["peak_active"] <= 4 and info["peak_queue"] <= 16
                assert info["lines"] == (CLIENTS * cycles + 2) * ROWS + 4
                assert not any(info[k] for k in ("failed", "expired", "cancelled", "invalid", "rejected", "status_5xx"))
                result.update(peak_active=info["peak_active"], peak_queue=info["peak_queue"])
            check(conn, ("/health", None, {"api": 2}))
    with contextlib.closing(sqlite3.connect(root / "paddock.db")) as db:
        expected = [(number, *row) for number, actor in enumerate(("red", "blue"), 1)
                    for row in fixtures(actor, (cycles - 1) % 2)]
        assert list(db.execute("SELECT team,lap,ms FROM laps ORDER BY team,lap")) == expected
    print(json.dumps(result), flush=True)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kit", required=True, type=Path)
    parser.add_argument("--cycles", type=int, default=400, choices=range(1, 2001), metavar="1..2000")
    parser.add_argument("--pairs", type=int, default=4, choices=range(1, 9))
    parser.add_argument("--trial-loopback", action="store_true", help="dedicated trusted host only")
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("assertions are required")
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="paddock-compare-", dir="/tmp") as tmp:
        work = Path(tmp)
        if args.trial_loopback:
            (work / "isolated-loopback-test").touch()
        kit = args.kit.resolve()
        subprocess.run(["sha256sum", "-c", "SHA256SUMS"], cwd=kit, check=True)
        peer = work / "peer"
        subprocess.run(["rustc", "--edition", "2021", "-O", "-Dwarnings",
                        Path(__file__).with_name("peer.rs"), "-C", "link-arg=-l:libsqlite3.so.0",
                        "-o", peer], check=True, timeout=90)
        sql = ctypes.CDLL("libsqlite3.so.0")
        sql.sqlite3_libversion.restype = ctypes.c_char_p
        print("backend SQLite", sql.sqlite3_libversion().decode(), "verifier SQLite",
              sqlite3.sqlite_version, flush=True)
        print("Alternating payloads; 4 clients / 4 workers / FIFO 16", flush=True)
        runs = []
        for i in range(args.pairs):
            for name in (("thorn", "rust") if i % 2 == 0 else ("rust", "thorn")):
                runs.append(replay(name, kit / "paddock-v2", peer, work / f"{name}{i}",
                                   work / "pki", args.cycles))
        for name in ("thorn", "rust"):
            print(name, "median per-block metrics", json.dumps({
                k: statistics.median(r[k] for r in runs if r["backend"] == name)
                for k in ("requests_s", "p50_ms", "p95_ms", "p99_ms", "peak_kib")}))
