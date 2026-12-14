"""Prove that the real Phase 16 app imports and recovers using new local files."""
import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import sqlite3
import subprocess
import sys
import zlib

from import_capture import MAX_BYTES, decode

CATALOGUE = Path(__file__).resolve().parents[2] / "catalogue"
IMPORTED = "Icicle test lane"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def run(thorn, source, out):
    out.mkdir()
    require(source.is_file(), "use a saved local emulator capture")
    with source.open("rb") as f:
        src = f.read(MAX_BYTES+1)
    trace = decode(src)
    want = [(IMPORTED, i, filtered) for i, _, filtered in trace.rows]
    version = platform.python_version()
    commands = []

    def command(args, *, failed=False):
        t = subprocess.run(args, cwd=out, capture_output=True, timeout=120)
        commands.append({"command": [Path(args[0]).name, *map(str, args[1:])],
                         "status": t.returncode, "stdout": t.stdout.decode("utf8", "replace"),
                         "stderr": t.stderr.decode("utf8", "replace")})
        require(t.returncode == int(failed) and (not failed or t.stderr),
                f"{args}: status {t.returncode}, {t.stderr[-1000:]!r}")
        return t.stdout

    def convert(capture, output, *, label=IMPORTED, failed=False):
        return command([sys.executable, str(Path(__file__).with_name("import_capture.py")),
                        capture, output, "--label", label], failed=failed)

    original = "bench.uart"
    (out / original).write_bytes(src)
    convert(original, "bench.jsonl")
    good = (out / "bench.jsonl").read_bytes()
    convert(original, "bench.jsonl", failed=True)
    require((out / "bench.jsonl").read_bytes() == good, "converter replaced an existing file")

    lines = src.splitlines(keepends=True)
    old_crc = lines[-1].split()[2]
    altered = b"".join(lines[:-1]) + lines[-1].replace(old_crc, f"{int(old_crc, 16)^1:08x}".encode(), 1)
    wrong = lines.copy()
    field = wrong[2].split()
    field[3] = str(10000 if field[3] != b"10000" else 14095).encode()
    wrong[2] = b" ".join(field) + b"\n"
    checksum = f"{zlib.crc32(b''.join(wrong[2:-1])):08x}".encode()
    wrong[-1] = wrong[-1].replace(wrong[-1].split()[2], checksum, 1)
    wrong_order = lines.copy()
    wrong_order[2] = wrong_order[2].replace(b"D 1 ", b"D 2 ", 1)
    damaged = {
        "truncated": b"".join(lines[:-1]),
        "after-trailer": src + b"THORN22 1\n",
        "checksum": altered,
        "filter-not-just-checksum": b"".join(wrong),
        "sequence": b"".join(wrong_order),
        "size": b"x"*(MAX_BYTES+1),
    }
    errors = ("complete begin/end pair", "complete begin/end pair", "checksum mismatch",
              "independent integer reference", "sample out of order", "oversized capture")
    for (name, contents), expected in zip(damaged.items(), errors, strict=True):
        (out / (name+".uart")).write_bytes(contents)
        convert(name+".uart", name+".jsonl", failed=True)
        require(not (out / (name+".jsonl")).exists(), "invalid capture produced output")
        require(expected in commands[-1]["stderr"], f"{name}: wrong rejection")
    convert(original, "label.jsonl", label="a"*129, failed=True)
    require(not (out / "label.jsonl").exists(), "invalid label produced output")

    shutil.copyfile(CATALOGUE / "thorn.toml", out / "thorn.toml")
    shutil.copytree(CATALOGUE / "src", out / "src")
    command([thorn, "build"])
    app = out / "target" / ("catalogue.exe" if os.name == "nt" else "catalogue")
    db = "bench.db"
    command([app, "migrate", db])
    report = command([app, "import", db, "jsonl", "bench.jsonl"])
    require(report.strip() == f"committed {len(want)}".encode(), "catalogue did not commit expected rows")
    summary = [{"car": IMPORTED, "laps": len(want), "total_ms": sum(ms for _, _, ms in want),
                "best_ms": min(ms for _, _, ms in want)}]

    def state():
        require([json.loads(x) for x in command([app, "summary", db]).splitlines()] == summary,
                "catalogue summary differs")
        with closing(sqlite3.connect(out / db)) as conn:
            require(conn.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
                    "database integrity check failed")
            require(conn.execute("SELECT car,lap,ms FROM laps ORDER BY car,lap").fetchall() == want,
                    "SQLite state differs")

    state()
    command([app, "export", db, "jsonl", "export.jsonl"])
    exported = [json.loads(x) for x in (out / "export.jsonl").read_bytes().splitlines()]
    require(exported == [dict(car=car, lap=lap, ms=ms) for car, lap, ms in want] + [{"end": len(want)}],
            "round-trip export differs")
    command([app, "import", db, "jsonl", "bench.jsonl"], failed=True)
    state()
    # Make valid new rows with a distinct primary key before a missing
    # trailer so a transaction that incorrectly commits staged rows will fail.
    convert(original, "interrupted.jsonl", label="Unfinished new lane")
    broken = out / "interrupted.jsonl"
    broken.write_bytes(b"".join(broken.read_bytes().splitlines(keepends=True)[:-1]))
    command([app, "import", db, "jsonl", broken.name], failed=True)
    state()

    for item in commands:
        # Keep caller-local absolute path prefixes out of portable receipts.
        item["command"] = [Path(x).name if Path(x).is_absolute() else x for x in item["command"]]
        for name in ("stdout", "stderr"):
            item[name] = item[name].replace(str(out), "<receipt>").replace(out.as_posix(), "<receipt>")
    receipt = {
        "platform": platform.system() + " " + platform.machine(), "python": version,
        "python_sqlite_oracle": sqlite3.sqlite_version, "rows": len(want),
        "capture_sha256": hashlib.sha256(src).hexdigest(), "summary": summary,
        "export_sha256": hashlib.sha256((out / "export.jsonl").read_bytes()).hexdigest(),
        "converter_rejected": list(damaged) + ["overwrite", "label"],
        "rollback": ["duplicate import", "missing trailer after new valid rows"], "commands": commands,
    }
    with (out / "catalogue.json").open("x", encoding="utf8", newline="\n") as f:
        json.dump(receipt, f, sort_keys=True, indent=2)
        f.write("\n")
    print(f"catalogue committed and re-exported {len(want)} exact rows; failed imports retained them")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--thorn", type=Path, required=True)
    args.add_argument("--capture", type=Path, required=True)
    args.add_argument("--out", type=Path, required=True, help="new directory, no existing database")
    opts = args.parse_args()
    run(opts.thorn.resolve(), opts.capture.resolve(), opts.out.resolve())
