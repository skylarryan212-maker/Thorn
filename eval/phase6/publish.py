"""Copy the Phase 6 materials and derived results into the repository, once grading is locked.

Copies the two projects (starters, milestones, references, hidden suites and their generators),
the Thorn references, and for every run its metadata, progress log, per-milestone results,
grades and snapshots. Raw transcripts are never copied: they hold the local Claude Code
configuration. The machine's run directory is replaced by %TEMP%/p6/RUN everywhere.

Usage: python publish.py REPO/eval/phase6
"""
from __future__ import annotations

import json
import re
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SKIP = {"target", "__pycache__", ".ruff_cache", ".pytest_cache", "Cargo.lock.bak"}
RESULT_FIELDS = ("subtype", "is_error", "num_turns", "duration_ms", "duration_api_ms", "result",
                 "total_cost_usd", "usage", "modelUsage", "stop_reason", "terminal_reason",
                 "_exit", "_seconds")


def redact(text: str) -> str:
    """The machine's temporary directory, in any spelling, becomes %TEMP%."""
    text = re.sub(r"[A-Za-z]:[\\/]+Users[\\/]+[^\\/\s\"']+[\\/]+AppData[\\/]+Local[\\/]+Temp[\\/]+p6",
                  "%TEMP%/p6", text)
    text = re.sub(r"/c/Users/[^/\s\"']+/AppData/Local/Temp/p6", "%TEMP%/p6", text)
    text = re.sub(r"[A-Za-z]:[\\/]+Users[\\/]+[^\\/\s\"']+[\\/]+AppData[\\/]+Local[\\/]+Temp", "%TEMP%", text)
    text = re.sub(r"/c/Users/[^/\s\"']+/AppData/Local/Temp", "%TEMP%", text)
    return text


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(redact(text), encoding="utf-8", newline="\n")


def copy_tree(src: Path, dst: Path) -> None:
    for p in src.rglob("*"):
        if any(part in SKIP for part in p.relative_to(src).parts) or not p.is_file():
            continue
        out = dst / p.relative_to(src)
        out.parent.mkdir(parents=True, exist_ok=True)
        data = p.read_bytes()
        try:
            out.write_text(redact(data.decode("utf-8")), encoding="utf-8", newline="")
        except UnicodeDecodeError:
            out.write_bytes(data)


def main() -> None:
    dest = Path(sys.argv[1]).resolve()
    for project in ("laps", "budget"):
        target = dest / project
        if target.exists():
            shutil.rmtree(target)
        copy_tree(HERE / project, target)
    refdocs = dest / "refdocs"
    if refdocs.exists():
        shutil.rmtree(refdocs)
    copy_tree(HERE / "refdocs", refdocs)
    runs = dest / "runs"
    if runs.exists():
        shutil.rmtree(runs)
    for run_dir in sorted((HERE / "runs").iterdir()):
        if not (run_dir / "meta.json").exists():
            continue
        out = runs / run_dir.name
        out.mkdir(parents=True)
        meta = json.loads((run_dir / "meta.json").read_text(encoding="utf-8"))
        write(out / "meta.json", json.dumps(meta, indent=1) + "\n")
        log = run_dir / "log.txt"
        if log.exists():
            write(out / "log.txt", log.read_text(encoding="utf-8"))
        for k in range(1, 5):
            result = run_dir / f"m{k}.result.json"
            if result.exists():
                data = json.loads(result.read_text(encoding="utf-8"))
                kept = {key: data.get(key) for key in RESULT_FIELDS if key in data}
                write(out / f"m{k}.result.json", json.dumps(kept, indent=1) + "\n")
            grade = run_dir / f"grade-m{k}.json"
            if grade.exists():
                write(out / f"grade-m{k}.json", grade.read_text(encoding="utf-8"))
            snap = run_dir / f"m{k}"
            if snap.is_dir():
                copy_tree(snap, out / "snapshots" / f"m{k}")
    # Derived results: summarize.py's tables data, the /tmp audit and the probe watcher's log.
    results = dest / "results"
    if results.exists():
        shutil.rmtree(results)
    for name in ("laps.json", "budget.json", "tmp-audit.txt", "regrade.txt"):
        if (HERE / "runs" / name).exists():
            write(results / name, (HERE / "runs" / name).read_text(encoding="utf-8"))
    if (HERE / "runs" / "watch.log").exists():
        write(runs / "watch.log", (HERE / "runs" / "watch.log").read_text(encoding="utf-8"))
    marks = private_markers()
    leaks = [str(p.relative_to(dest)) for p in dest.rglob("*") if p.is_file()
             and any(m in p.read_bytes().lower() for m in marks)]
    if leaks:
        raise SystemExit(f"private text in {leaks[:10]}")
    print(f"published to {dest}")


def private_markers() -> list[bytes]:
    """Text that must not leave this machine, read here so that this file names none of it: the
    account name, and the hosts and lines of the global Claude Code instructions."""
    marks = {Path.home().name.lower()}
    instructions = Path.home() / ".claude" / "CLAUDE.md"
    if instructions.exists():
        text = instructions.read_text(encoding="utf-8")
        marks.update(h.lower() for h in re.findall(r"`ssh\s+([\w.-]+)", text))
        marks.update(line.strip().lower() for line in text.splitlines() if len(line.strip()) >= 24)
    return [m.encode() for m in marks if len(m) >= 3]


if __name__ == "__main__":
    main()
