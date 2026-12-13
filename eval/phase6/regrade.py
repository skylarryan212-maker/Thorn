"""Grade every snapshot again with the current grade.py and compare with the grade recorded when it
was taken.

Usage: python regrade.py [--jobs N] [RUN...]    (default: every run)
Prints one line per snapshot that differs and a summary; writes runs/regrade.txt.
"""
from __future__ import annotations

import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import grade

HERE = Path(__file__).resolve().parent
RUNS = HERE / "runs"


def snapshot_dir(run: str, k: int) -> Path:
    """runs/RUN/mK where the trials ran; runs/RUN/snapshots/mK where they are published."""
    published = RUNS / run / "snapshots" / f"m{k}"
    return published if published.is_dir() else RUNS / run / f"m{k}"


def snapshots(runs: list[str]) -> list[tuple[str, int, dict]]:
    out = []
    for run in runs:
        meta = json.loads((RUNS / run / "meta.json").read_text(encoding="utf-8"))
        k = 1
        while snapshot_dir(run, k).is_dir():
            out.append((run, k, meta))
            k += 1
    return out


def check(item: tuple[str, int, dict]) -> str:
    run, k, meta = item
    project = meta.get("project", "laps")
    recorded = json.loads((RUNS / run / f"grade-m{k}.json").read_text(encoding="utf-8"))
    now = grade.grade(meta["language"], snapshot_dir(run, k), HERE / project / "hidden" / f"m{k}.json",
                      program=project)
    before = (recorded["passed"], recorded["cases"])
    after = (now["passed"], now["cases"])
    same = (before == after and recorded["built"] == now["built"]
            and set(recorded["failures"]) == set(now["failures"]))
    status = "same" if same else "DIFFERS"
    return f"{run} m{k} {meta['language']}: recorded {before[0]}/{before[1]}, now {after[0]}/{after[1]} {status}"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("runs", nargs="*")
    args = parser.parse_args()
    runs = args.runs or sorted(p.name for p in RUNS.iterdir() if (p / "meta.json").exists())
    items = snapshots(runs)
    if not items:
        raise SystemExit("no snapshots found")
    for run in runs:
        grades = {p.stem.removeprefix("grade-m") for p in (RUNS / run).glob("grade-m*.json")}
        if not grades or grades != {str(k) for name, k, _ in items if name == run}:
            raise SystemExit(f"{run}: incomplete set of snapshots or grades")
    with ThreadPoolExecutor(args.jobs) as pool:
        lines = list(pool.map(check, items))
    differ = [line for line in lines if line.endswith("DIFFERS")]
    summary = f"{len(lines)} snapshots graded again, {len(differ)} differ from the recorded grade"
    (RUNS / "regrade.txt").write_text("\n".join(lines + ["", summary]) + "\n", encoding="utf-8", newline="\n")
    for line in differ:
        print(line)
    print(summary)
    if differ:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
