"""Run the real collector against fixed and seeded independent policy oracles."""
import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import random
import re
import shutil
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

from trace_to_input import need

EXAMPLE = Path(__file__).resolve().parents[1]
SEED = 23
STAMP = re.compile(r"(0|[1-9][0-9]{0,5}) (.*)", re.DOTALL)
PAYLOAD = re.compile(r"(sample|end) (0|[1-9][0-9]{0,6})")


def command(root, argv, *, want=0, timeout=120, env=None, executable=None):
    run = subprocess.run(argv, executable=executable, cwd=root, capture_output=True,
                         timeout=timeout, env=env)
    need(run.returncode == want, f"{argv}, exit={run.returncode}: {run.stdout[-500:]!r} {run.stderr[-500:]!r}")
    return run.stdout


def application(thorn, root):
    shutil.copyfile(EXAMPLE / "thorn.toml", root / "thorn.toml")
    shutil.copytree(EXAMPLE / "src", root / "src")
    shutil.copytree(EXAMPLE / "native", root / "native")
    command(root, [thorn, "check"])
    command(root, [thorn, "build"])
    return root / "target" / ("collector.exe" if os.name == "nt" else "collector")


def collector(root, app, *argv, want=0):
    return command(root, [os.path.relpath(app, root), *argv], executable=app, want=want)


def result_json(blob):
    return [json.loads(line) for line in blob.splitlines()]


def inspect(db):
    with closing(sqlite3.connect(db)) as c:
        need(c.execute("PRAGMA integrity_check").fetchall() == [("ok",)], "database corrupt")
        need(not c.execute("PRAGMA foreign_key_check").fetchall(), "orphan child rows")
        batches = c.execute("SELECT id,count FROM batches ORDER BY id").fetchall()
        values = c.execute("SELECT batch,seq,ms FROM samples ORDER BY batch,seq").fetchall()
    return batches, values


def verify_paths(app, root):
    probe = root / "path ch\u00e9cks"
    probe.mkdir()
    plain_db, plain_input = "ASCII capture.db", "ASCII samples.txt"
    unicode_db, unicode_input = "caf\u00e9.db", "Ren\u00e9.txt"
    for name in (plain_input, unicode_input):
        (probe / name).write_bytes(b"sample 12017\nend 1\n")
    collector(probe, app, "init", plain_db)
    tail = ("8", "0", "live", "quiet")
    collector(probe, app, "ingest", plain_db, "control", plain_input, *tail)
    expected = [dict(kind="status", batch="control", found=True, samples=1, total_ms=12017)]
    need(result_json(collector(probe, app, "status", plain_db, "control")) == expected,
         "ASCII filenames did not address the expected files")

    if os.name == "nt":
        message = b"collector on Windows requires ASCII command-line arguments and executable path"

        def denied(*args):
            before = {p.name: p.read_bytes() for p in probe.iterdir()}
            need(collector(probe, app, *args, want=2).splitlines() == [message],
                 "Windows did not clearly refuse the unsupported original argument")
            need({p.name: p.read_bytes() for p in probe.iterdir()} == before,
                 "refused Windows arguments created or changed a file")

        denied("init", unicode_db)
        shutil.copyfile(probe / plain_db, probe / unicode_db)
        denied("status", unicode_db, "control")
        denied("ingest", unicode_db, "unicode-db", plain_input, *tail)
        denied("ingest", plain_db, "unicode-input", unicode_input, *tail)
        alias = probe / "collect\u00e9.exe"
        shutil.copyfile(app, alias)
        need(command(probe, [alias, "init", "unexpected.db"], want=2).splitlines() == [message]
             and not (probe / "unexpected.db").exists(), "non-ASCII Windows launcher was not refused")
        print("ASCII relative paths from a UTF-8 directory and five Windows non-ASCII refusals passed")
    else:
        collector(probe, app, "init", unicode_db)
        collector(probe, app, "ingest", unicode_db, "control", unicode_input, *tail)
        need(result_json(collector(probe, app, "status", unicode_db, "control")) == expected
             and inspect(probe / unicode_db) == ([("control", 1)], [("control", 1, 12017)]),
             "UTF-8 filenames did not address the expected files")
        print("ASCII and UTF-8 path controls passed")


def model(raw, memory, deadline):
    """A plain append-only Python oracle, independent of the checked Thorn buffer."""
    events, values = [], []
    result = None
    known_clock = 0
    lines = raw.split(b"\n")
    for index, data in enumerate(lines):
        at = known_clock
        text = ""
        if index == len(lines)-1:
            result = "read_error" if data else "incomplete"
        elif len(data) >= 103:
            result = "read_error"
        else:
            try:
                unit = data.decode("utf-8")
            except UnicodeError:
                unit = None
                result = "read_error"
            if unit is not None:
                match = STAMP.fullmatch(unit)
                if not match or not known_clock <= int(match[1]) <= 600000:
                    result = "clock_error"
                else:
                    at, text = int(match[1]), match[2]
                    if len(text.encode("utf8")) > 95:
                        text = ""
                        result = "read_error"
                    elif deadline and at >= deadline:
                        result = "deadline"
                    elif text == "cancel":
                        result = "cancelled"
                    elif fields := PAYLOAD.fullmatch(text):
                        value = int(fields[2])
                        if fields[1] == "sample":
                            if not 10000 <= value <= 1200000:
                                result = "corrupt"
                            elif (len(values)+1)*8 > memory:
                                result = "exhausted"
                            else:
                                values.append(value)
                        elif not 1 <= value <= 65536:
                            result = "corrupt"
                        elif value != len(values):
                            result = "count_mismatch"
                        elif index+1 != len(lines)-1 or lines[-1]:
                            result = "trailing"
                        else:
                            result = "publish"
                    else:
                        result = "corrupt"
        events.append(dict(kind="event", at_ms=at, staged=len(values), record=text,
                           decision=result or "staged"))
        known_clock = at
        if result:
            break
    need(result is not None, "oracle terminated without a decision")
    return ("committed" if result == "publish" else result), values, events


def generated():
    rng = random.Random(SEED)
    for i in range(72):
        count = rng.randrange(1, 13)
        capacity = rng.randrange(0, 17)
        clock = 0
        lines = []
        for _ in range(count):
            clock += rng.randrange(3)
            lines.append(f"{clock} sample {rng.randrange(10000, 1200001)}\n")
        choice = i % 6
        if choice == 0:
            lines.insert(rng.randrange(count), "0 sample 5555\n")
        elif choice == 1:
            lines.append(f"{clock} cancel\n")
        elif choice == 2:
            lines.append(f"{clock} end {count+1}\n")
        elif choice in (3, 4):
            lines.append(f"{clock} end {count}\n")
        else:
            lines.append(f"{clock} sample 12000")
        deadline = 0 if i % 4 == 1 else rng.randrange(clock+4)
        yield f"seed-{i:02d}", capacity*8, deadline, "".join(lines).encode("utf8"), None


def verify(thorn, root):
    app = application(thorn, root)
    verify_paths(app, root)

    def cli(*argv, want=0):
        return collector(root, app, *argv, want=want)

    db = "capture.db"
    cli("init", db)
    expected = {}
    totals = {}

    def status(name):
        value = result_json(cli("status", db, name))
        found = expected.get(name, [])
        need(value == [dict(kind="status", batch=name, found=name in expected,
                            samples=len(found), total_ms=sum(found))], "wrong restart status")

    def state():
        want_batches = [(name, len(values)) for name, values in sorted(expected.items())]
        want_rows = [(name, seq, value) for name, values in sorted(expected.items())
                     for seq, value in enumerate(values, 1)]
        need(inspect(root / db) == (want_batches, want_rows), "ledger differs from oracle")

    def run(name, raw, memory, deadline, clock="logical", result=None):
        filename = name + ".tsv"
        (root / filename).write_bytes(raw)
        args = ("ingest", db, name, filename, str(memory), str(deadline), clock, "trace")
        buff = cli(*args, want=0 if result == "committed" else 1)
        return buff, result_json(buff)

    def convert(src, dst, *, want=0):
        return command(root, [sys.executable, str(EXAMPLE / "tools" / "trace_to_input.py"), src, dst], want=want)

    fixed = json.loads((EXAMPLE / "tests" / "protocol_cases.json").read_text(encoding="utf8"))
    cases = [(x["name"], x["bytes"], x["deadline"], x["input"].encode("utf8"), x["outcome"]) for x in fixed]
    cases += list(generated())
    cases += [
        ("record-budget", 8, 0, b"0 " + b"x"*96 + b"\n", "read_error"),
        ("bad-utf8", 8, 0, b"0 sample \xff\n", "read_error"),
    ]
    reviewed_rows = 0
    failure_replays = 0
    replay_failures = {"one-over-cap", "deadline-at-publish", "cancel-with-room",
                       "bad-sample", "empty-record", "no-footer-at-clean-lf", "incorrect-count"}
    for name, memory, deadline, raw, declared in cases:
        want, values, events = model(raw, memory, deadline)
        need(declared in (None, want), f"bad oracle fixture: {name}")
        original, got = run(name, raw, memory, deadline, result=want)
        header = dict(kind="policy", version=1, owned_bytes=memory, deadline_ms=deadline)
        result = dict(kind="result", status=want, durability="written" if want=="committed" else "none",
                      staged=len(values), at_ms=events[-1]["at_ms"], detail="")
        need(got == [header, *events, result], f"{name}: {got!r} != {result!r}, events {events!r}")
        reviewed_rows += len(events)
        if want == "committed":
            expected[name] = values
        totals[want] = totals.get(want, 0)+1
        status(name)
        if name in replay_failures or name == "extra-after-footer":
            log = root / (name+".jsonl")
            log.write_bytes(original)
            replayname = "replay-"+name
            output = root / (replayname+".tsv")
            if name == "extra-after-footer":
                convert(log, output, want=1)
                need(not output.exists(), "the trace cannot invent an unrecorded trailing record")
                continue
            convert(log, output)
            args = ("ingest", db, replayname, output.name, str(memory), str(deadline), "logical", "trace")
            need(cli(*args, want=1) == original, "replayed failure diagnostics differ")
            status(replayname)
            failure_replays += 1
    state()

    # Convert the actual live trace back to an input with observed times;
    # a new process and batch must make byte-for-byte the same decisions.
    payload = b"sample 12000\nsample 12004\nsample 12009\nend 3\n"
    live, live_rows = run("live-clock", payload, 24, 600000, "live", "committed")
    trace = root / "live-trace.jsonl"
    trace.write_bytes(live)
    replay = root / "replay.tsv"
    convert(trace, replay)
    convert(trace, replay, want=1)
    args = ("ingest", db, "live-replayed", replay.name, "24", "600000", "logical", "trace")
    need(cli(*args) == live, "live/replay decisions differ")
    expected["live-clock"] = expected["live-replayed"] = [12000, 12004, 12009]
    need(live_rows[-1]["staged"] == 3, "wrong live result")
    only_partial = root / "partial.jsonl"
    only_partial.write_bytes(b"\n".join(live.splitlines()[:-1])+b"\n")
    denied = root / "rejected.tsv"
    convert(only_partial, denied, want=1)
    need(not denied.exists(), "partial trace produced a replay")

    # A normal SQLite write failure after the first row must undo both the
    # batch marker and that row. New processes check and retry the same id.
    with closing(sqlite3.connect(root / db)) as c:
        c.executescript("CREATE TRIGGER test_stop BEFORE INSERT ON samples WHEN new.batch='restart' "
                        "AND new.seq=2 BEGIN SELECT raise(ABORT, 'ordinary fixture write stop'); END;")
    attempt = b"0 sample 12001\n1 sample 12002\n1 end 2\n"
    _, failed = run("restart", attempt, 16, 2, result="store_error")
    need(failed[-1]["status"] == "store_error" and failed[-1]["durability"] == "inspect"
         and "ordinary fixture write stop" in failed[-1]["detail"], "missing transaction failure")
    status("restart")
    state()
    with closing(sqlite3.connect(root / db)) as c:
        c.executescript("DROP TRIGGER test_stop;")
    _, success = run("restart", attempt, 16, 2, result="committed")
    need(success[-1]["status"] == "committed", "retry did not commit")
    expected["restart"] = [12001, 12002]
    status("restart")
    _, duplicate = run("restart", b"0 sample 19000\n1 end 1\n", 8, 2, result="duplicate")
    need(duplicate[-1]["status"] == "duplicate", "duplicate wasn't rejected")
    state()
    for args in (["9", "0", "logical", "quiet"], ["524296", "0", "logical", "trace"],
                 ["8", "600001", "logical", "quiet"], ["8", "0", "bad", "trace"]):
        cli("ingest", db, "bad-policy", replay.name, *args, want=2)
    status("bad-policy")
    folder = root / "not-a-file"
    folder.mkdir()
    denied = result_json(cli("ingest", db, "not-a-file", folder.name,
                             "8", "1", "logical", "trace", want=1))
    need(denied[-1]["status"] == "input_error" and denied[-1]["staged"] == 0,
         "non-file input entered the collector")
    status("not-a-file")
    receipt = dict(fixed=len(fixed), seed=SEED, seeded=72, other_boundary_cases=2, events=reviewed_rows,
                   decisions=totals, live_replay=True, failure_replays=failure_replays,
                   ledger_rows=sum(map(len, expected.values())),
                   restart_after_partial_write=True, repeat_id_unchanged=True, invalid_policies=4)
    (root / "functional.json").write_text(json.dumps(receipt, sort_keys=True, indent=2)+"\n", encoding="utf8")
    print(f"{len(cases)} exact policy sequences, {reviewed_rows} events, "
          f"{failure_replays} failure replays, live replay and transaction restart passed")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--thorn", type=Path, required=True)
    ap.add_argument("--out", type=Path)
    opts = ap.parse_args()
    thorn = opts.thorn.resolve()
    if os.name == "nt" and not thorn.is_file():
        thorn = thorn.with_suffix(".exe")
    if opts.out:
        out = opts.out.resolve()
        out.mkdir()
        verify(thorn, out)
    else:
        with TemporaryDirectory(prefix="thorn-collector-") as path:
            verify(thorn, Path(path).resolve())
