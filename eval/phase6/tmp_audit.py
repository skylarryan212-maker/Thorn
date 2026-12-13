"""Look for interference between concurrent runs through the shared temporary directory.

Agents sometimes write helper scripts to /tmp (Git Bash maps it to the user's temporary directory
for every process). Two runs that used the same /tmp name at overlapping times, each from its first
call naming it to its last call's result, could have used each other's file. This lists every /tmp
name each run used, and every pair of runs whose use of the same name overlapped. It also lists
commands that mention another run's directory.

Usage: python tmp_audit.py
"""
from __future__ import annotations

import argparse
import json
import re
from collections import defaultdict
from datetime import datetime
from pathlib import Path

import summarize
import trial

TMP = re.compile(r"(?:/tmp/|\$TMPDIR/|\$TEMP/|%TEMP%[\\/]|AppData[\\/]Local[\\/]Temp[\\/])([\w.\-]+)")
RUN_DIR = re.compile(r"p6[\\/](r\d\d)\b")


def stamp(value: str) -> datetime:
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def uses(run: str) -> list[tuple[datetime, datetime, str, str]]:
    """(call start, result time, kind, name) for every tool call naming /tmp or another run."""
    meta = trial.load_meta(run)
    path = summarize.transcript_of(meta)
    if path is None:
        return []
    rows = [json.loads(line) for line in path.open(encoding="utf-8")]
    finished = {}
    for r in rows:
        if r.get("type") == "user" and isinstance(r["message"].get("content"), list):
            for c in r["message"]["content"]:
                if isinstance(c, dict) and c.get("type") == "tool_result":
                    finished[c.get("tool_use_id")] = stamp(r["timestamp"])
    found = []
    for r in rows:
        if r.get("type") != "assistant":
            continue
        start = stamp(r["timestamp"])
        for b in r["message"].get("content") or []:
            if b.get("type") != "tool_use":
                continue
            end = finished.get(b.get("id"), start)
            text = json.dumps(b.get("input") or {})
            for name in set(TMP.findall(text)):
                if name != "p6":
                    found.append((start, end, "tmp", name))
            for other in set(RUN_DIR.findall(text)):
                if other != run:
                    found.append((start, end, "other-run", other))
    return found


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.parse_args()
    runs = sorted(p.name for p in trial.RUNS.iterdir() if (p / "meta.json").exists())
    spans = defaultdict(list)     # name -> [(first start, last end, run)]
    for run in runs:
        found = uses(run)
        tmp_names = sorted({n for _, _, kind, n in found if kind == "tmp"})
        others = sorted({n for _, _, kind, n in found if kind == "other-run"})
        if tmp_names or others:
            print(f"{run}: /tmp names {tmp_names}{'; OTHER RUNS ' + str(others) if others else ''}")
        per_name = defaultdict(list)
        for start, end, kind, name in found:
            if kind == "tmp":
                per_name[name].append((start, end))
        for name, calls in per_name.items():
            spans[name].append((min(c[0] for c in calls), max(c[1] for c in calls), run))
    print("\nruns whose use of the same /tmp name overlapped in time (first use to last use):")
    clashes = 0
    for name, runs_spans in sorted(spans.items()):
        for i, (a0, a1, ra) in enumerate(runs_spans):
            for b0, b1, rb in runs_spans[i + 1:]:
                if ra != rb and a0 <= b1 and b0 <= a1:
                    clashes += 1
                    print(f"  {name}: {ra} {a0:%H:%M:%S}-{a1:%H:%M:%S} and {rb} {b0:%H:%M:%S}-{b1:%H:%M:%S}")
    print(f"{clashes} overlapping pairs")
    total, outside = 0, []
    for run in runs:
        commands = shell_commands(run)
        total += len(commands)
        outside += [(run, c) for c in commands if not starts_in_run(c, trial.load_meta(run)["dir"])]
    print(f"\nshell commands that do not start with cd into the run directory: {len(outside)} of {total}")
    for run, c in outside:
        print(f"  {run}: {c[:120]!r}")


def shell_commands(run: str) -> list[str]:
    path = summarize.transcript_of(trial.load_meta(run))
    if path is None:
        return []
    out = []
    for line in path.open(encoding="utf-8"):
        r = json.loads(line)
        if r.get("type") != "assistant":
            continue
        for b in r["message"].get("content") or []:
            if b.get("type") == "tool_use" and b.get("name") in ("Bash", "PowerShell"):
                out.append((b.get("input") or {}).get("command") or "")
    return out


def starts_in_run(command: str, run_dir: str) -> bool:
    """The session rules ask for every shell command to begin with `cd RUN_DIR && `."""
    c = command.lstrip()
    return any(c.startswith(prefix) for prefix in (f"cd {run_dir} ", f"cd {run_dir}&", f'cd "{run_dir}"')) \
        or c == f"cd {run_dir}"


if __name__ == "__main__":
    main()
