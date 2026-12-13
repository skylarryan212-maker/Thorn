"""Actual CLI and offline catalogue checks; never use a user's working database."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import csv
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

SOURCE = Path(__file__).resolve().parent
CARS = ["Vega", "雪,🏁", 'R "team"\r\n24', "Éclair", "E\u0301clair", "O'Brien"]
HEADER = ["car", "lap", "ms"]


def command(root, *args, failure=False):
    p = subprocess.run(args, cwd=root, capture_output=True, timeout=180)
    expected = 1 if failure else 0
    if p.returncode != expected or (failure and not p.stderr):
        raise AssertionError((args, p.returncode, p.stdout[-300:], p.stderr[-1000:]))
    return p.stdout


def build(thorn, root):
    shutil.copy(SOURCE / "thorn.toml", root)
    shutil.copytree(SOURCE / "src", root / "src")
    shutil.copytree(SOURCE / "tests", root / "tests")
    for op in ("check", "test", "build"):
        command(root, thorn, op)
    stream = root / "stream-client"
    (stream / "src").mkdir(parents=True)
    shutil.copy(SOURCE / "thorn.toml", stream)
    shutil.copy(SOURCE / "tools/streams.th", stream / "src/main.th")
    command(stream, thorn, "run")
    assert (stream / "raw.bin").read_bytes() == bytes(range(256))
    for module in ("stream", "sqlite"):
        (stream / "src/main.th").write_text(
            f"use std.tasks\nuse std.{module} as io\n"
            "job(x)=str(io.open(x)?.id)\n"
            'print(tasks.map(["demo"],1,1,0,job)?)\n', encoding="utf8")
        rejected = subprocess.run([thorn, "check"], cwd=stream, capture_output=True, timeout=60)
        assert rejected.returncode == 1 and b"host or native" in rejected.stderr, rejected
    return root / "target" / ("catalogue.exe" if os.name == "nt" else "catalogue")


def source_rows(n):
    for i in range(n):
        # Duplicate times exercise deterministic tie-breaking.
        yield CARS[i % len(CARS)], i + 1, 70000 + (i * 13) % 127


def generate(path, n):
    stats = {}
    with path.open("w", encoding="utf8", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(HEADER)
        for car, lap, ms in source_rows(n):
            writer.writerow((car, lap, ms))
            count, total, best = stats.get(car, (0, 0, (ms, lap)))
            stats[car] = count + 1, total + ms, min(best, (ms, lap))
        writer.writerow(("end", n))
    return stats


def summaries(stats):
    return [dict(car=car, laps=count, total_ms=total, best_ms=best[0])
            for car, (count, total, best) in sorted(stats.items())]


def queries(root, app, db, stats):
    # Each command is a fresh process; no in-memory index to lean on.
    out = command(root, app, "summary", db)
    assert [json.loads(row) for row in out.splitlines()] == summaries(stats)
    ms, lap = stats["Vega"][2]
    assert json.loads(command(root, app, "best", db, "Vega")) == dict(ms=ms, lap=lap)
    command(root, app, "best", db, "absent", failure=True)


def inspect(db, expected, version=2):
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert conn.execute("PRAGMA user_version").fetchone()[0] == version
        assert conn.execute("SELECT car,lap,ms FROM laps ORDER BY car,lap").fetchall() == expected
        plan = conn.execute("EXPLAIN QUERY PLAN SELECT lap,ms FROM laps WHERE car=? "
                            "ORDER BY ms,lap LIMIT 1", ("Vega",)).fetchall()
        assert ("laps_by_time" in str(plan)) == (version == 2), plan


def round_trip(root, app, db, expected, stats):
    for fmt in ("csv", "jsonl"):
        output = root / ("out." + fmt)
        command(root, app, "export", db, fmt, output.name)
        original = output.read_bytes()
        assert original.endswith(b"\n")
        command(root, app, "export", db, fmt, output.name, failure=True)
        assert output.read_bytes() == original
        with output.open(encoding="utf8", newline="") as f:
            if fmt == "csv":
                rows = list(csv.reader(f, strict=True))
                assert rows[0] == HEADER and rows[-1] == ["end", str(len(expected))]
                assert [(car, int(lap), int(ms)) for car, lap, ms in rows[1:-1]] == expected
            else:
                rows = [json.loads(line) for line in f]
                assert rows[-1] == {"end": len(expected)}
                assert rows[:-1] == [dict(zip(HEADER, row)) for row in expected]
        fresh = fmt + "-copy.db"
        command(root, app, "migrate", fresh)
        command(root, app, "import", fresh, fmt, output.name)
        queries(root, app, fresh, stats)
        inspect(root / fresh, expected)


def rejection(root, app, db, expected):
    # At least one otherwise valid lap before every error. Nothing commits.
    csv_prefix = b"car,lap,ms\npartial,8,72000\n"
    json_prefix = b'{"ms":72000,"lap":8,"car":"partial"}\n'
    # Provide the correct end count behind malformed data rows, so a
    # permissive decoder cannot pass merely by detecting a missing trailer.
    csv_data = [
        b'"incomplete\n', b'"closed"!,3,74000\n', b'A\rB,3,74000\n',
        b"x" * 4096 + b",3,74000\n", b"a\x00b,3,74000\n",
        b"a,03,74000\n", b"a,3,99\n", b"partial,8,73000\n",
        b"\xc0\xaf,3,74000\n", b"\xed\xa0\x80,3,74000\n",
        b"\xf8,3,74000\n", b"\xc2!,3,74000\n",
    ]
    json_data = [
        b'{"car":null,"lap":4,"ms":88000}\n',
        b'{"car":"\\uD800","lap":4,"ms":88000}\n',
        b'{"car":"\xff","lap":4,"ms":88000}\n',
    ]
    failures = {
        "csv": (csv_prefix, [
            b"", b"end,1", b"end,2\n", b"end,1\nnext,3,74000\n",
            b"X,3,74000", b"\xf0\x9f",
        ] + [row + b"end,2\n" for row in csv_data]),
        "jsonl": (json_prefix, [
            b"", b'{"end":1}', b'{"end":1}\nnull\n', b'{"end":3}\n',
            b'{"end":1,"end":1}\n', b'{"end":"1"}\n', b'{"end":1.0}\n',
            b'{"end":',
        ] + [row + b'{"end":2}\n' for row in json_data]),
    }
    for fmt, (prefix, tails) in failures.items():
        for tail in tails:
            (root / "bad").write_bytes(prefix + tail)
            command(root, app, "import", db, fmt, "bad", failure=True)
    inspect(root / db, expected)


def interrupt(root, app, db, expected, stats):
    # Feed more than the SQLite page cache, withhold EOF and the trailer,
    # and kill this child only after its transaction has staged 4096 laps.
    line = "interrupted" + "x" * 110
    payload = "car,lap,ms\n" + "".join(f"{line},{i},78000\n" for i in range(1, 4200))
    with subprocess.Popen([app, "import", db, "csv", "-"], cwd=root, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        def feed():
            child.stdin.write(payload.encode())
            child.stdin.flush()
            return child.stdout.readline()
        with ThreadPoolExecutor(max_workers=1) as pool:
            try:
                assert pool.submit(feed).result(timeout=60).strip() == b"staged 4096"
                assert child.poll() is None
            finally:
                if child.poll() is None:
                    child.kill()
                child.wait(timeout=15)
    # Let the real catalogue client, not the Python oracle, recover first.
    queries(root, app, db, stats)
    inspect(root / db, expected)


def migrations(root, app, db, expected, stats):
    with closing(sqlite3.connect(root / db)) as src, closing(sqlite3.connect(root / "backup")) as dst:
        src.backup(dst)
    command(root, app, "downgrade", db)
    inspect(root / db, expected, version=1)
    command(root, app, "summary", db, failure=True)
    command(root, app, "downgrade", db, failure=True)
    command(root, app, "migrate", db)
    command(root, app, "migrate", db)
    inspect(root / db, expected)
    shutil.copyfile(root / "backup", root / "restore.db")
    queries(root, app, "restore.db", stats)
    inspect(root / "restore.db", expected)
    with closing(sqlite3.connect(root / "other.db")) as foreign:
        foreign.execute("CREATE TABLE untouched(n)")
        command(root, app, "migrate", "other.db", failure=True)
        foreign.execute("PRAGMA user_version=3")
        command(root, app, "migrate", "other.db", failure=True)
        assert foreign.execute("PRAGMA user_version").fetchone() == (3,)
        assert foreign.execute("SELECT name FROM sqlite_master").fetchall() == [("untouched",)]


def fixture(root, app, small):
    n = 36 if small else 4102
    stats = generate(root / "laps.csv", n)
    expected = sorted(source_rows(n))
    db = "laps.db"
    command(root, app, "migrate", ":memory:", failure=True)
    command(root, app, "summary", db, failure=True)
    assert not (root / db).exists()
    command(root, app, "migrate", db)
    committed = command(root, app, "import", db, "csv", "laps.csv")
    assert committed.splitlines()[-1] == f"committed {n}".encode()
    queries(root, app, db, stats)
    inspect(root / db, expected)
    round_trip(root, app, db, expected, stats)
    rejection(root, app, db, expected)
    if not small:
        interrupt(root, app, db, expected, stats)
    migrations(root, app, db, expected, stats)
    print(f"{n} rows, independent CSV, JSON Lines, ordered SQL, summary, best and recovery: OK")
    print("Process termination:", "skipped (--small)" if small else "verified rollback")


def measure(root, app):
    if sys.platform != "linux":
        raise SystemExit("--measure requires Linux wait4 and cc")
    peak = root / "peak"
    command(root, "cc", "-O2", SOURCE / "tools/peak.c", "-o", peak)
    print("rows,input_bytes,database_bytes,importer_peak_kib")
    peaks = []
    for n in (4096, 65536, 524288):
        with TemporaryDirectory(dir=root) as temp:
            work = Path(temp)
            stats = generate(work / "laps.csv", n)
            command(work, app, "migrate", "logs.db")
            out = command(work, peak, app, "import", "logs.db", "csv", "laps.csv")
            assert out.splitlines()[-2] == f"committed {n}".encode()
            key, kb = out.splitlines()[-1].split()
            assert key == b"peak_kib" and int(kb) > 0
            peaks.append(int(kb))
            queries(work, app, "logs.db", stats)
            print(n, (work / "laps.csv").stat().st_size, (work / "logs.db").stat().st_size,
                  int(kb), sep=",", flush=True)
    # A coarse regression check, not an assertion of a universal RSS limit.
    assert max(peaks) <= peaks[0] + 4096, peaks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", required=True, type=Path)
    parser.add_argument("--small", action="store_true", help="short mode for debug allocator")
    parser.add_argument("--measure", action="store_true", help="also measure larger Linux imports")
    args = parser.parse_args()
    if not __debug__:
        parser.error("do not disable verification with python -O")
    with TemporaryDirectory(prefix="thorn-catalogue-") as tmp:
        root = Path(tmp)
        app = build(args.thorn.resolve(), root)
        fixture(root, app, args.small)
        if args.measure:
            measure(root, app)


if __name__ == "__main__":
    main()
