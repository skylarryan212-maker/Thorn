"""Summarize Phase 6 runs: tokens, acceptance and context composition per run and per cell.

Usage: python summarize.py [RUN ...] [--json OUT.json] [--markdown OUT.md]
With no runs named, every run in runs/ that has a transcript is included.
"""
from __future__ import annotations

import argparse
import json
import os
import re
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
import sys  # noqa: E402

sys.path.insert(0, str(HERE))
from analyze import Analyzer  # noqa: E402
import trial  # noqa: E402

HARNESS = {"sonnet": 8000, "haiku": 8820}
PROJECTS = Path(os.path.expanduser("~/.claude/projects"))


def transcript_of(meta: dict) -> Path | None:
    slug = re.sub(r"[^A-Za-z0-9]", "-", meta["dir"].replace("/", "\\"))
    sessions = [s for s in meta.get("sessions", []) if s]
    if not sessions:
        return None
    path = PROJECTS / slug / f"{sessions[-1]}.jsonl"
    return path if path.is_file() else None


def cell_of(meta: dict) -> str:
    lang = {"thorn": "th", "rust": "rs", "python": "py"}[meta["language"]]
    if meta["language"] == "thorn" and meta.get("reference") == "quick":
        lang = "tq"
    return f"{meta['model'][0].upper()}-{lang}"


def source_tokens(snapshot: Path) -> int:
    from analyze import proxy

    total = 0
    for p in snapshot.rglob("*"):
        if not p.is_file() or p.suffix not in (".th", ".rs", ".py"):
            continue
        if any(part in ("fixtures", "target", "__pycache__") for part in p.parts):
            continue
        total += proxy(p.read_text(encoding="utf-8", errors="replace"))
    return total


def run_summary(run: str) -> dict | None:
    meta = trial.load_meta(run)
    path = transcript_of(meta)
    if path is None:
        return None
    reference = None
    if meta["language"] == "thorn":
        reference = (HERE / "refdocs" / f"THORN.{meta['reference']}.md").read_text(encoding="utf-8")
    analysis = Analyzer(meta["dir"], HARNESS[meta["model"]], reference).run(path)
    milestones = {}
    previous_cost = 0.0
    for k in (1, 2, 3, 4):
        g = trial.RUNS / run / f"grade-m{k}.json"
        if not g.exists():
            continue
        grade = json.loads(g.read_text(encoding="utf-8"))
        result_path = trial.RUNS / run / f"m{k}.result.json"
        result = json.loads(result_path.read_text(encoding="utf-8")) if result_path.exists() else {}
        a = analysis["milestones"].get(k, {})
        cumulative = result.get("total_cost_usd") or previous_cost   # the session's running total
        cost, previous_cost = cumulative - previous_cost, cumulative
        milestones[k] = {
            "accepted": grade["built"] and grade["passed"] == grade["cases"],
            "passed": grade["passed"], "cases": grade["cases"],
            "tokens": a.get("input", 0) + a.get("output", 0),
            "input": a.get("input", 0), "output": a.get("output", 0), "thinking": a.get("thinking", 0),
            "cache_read": a.get("cache_read", 0), "cache_write": a.get("cache_write", 0),
            "uncached": a.get("uncached", 0), "calls": a.get("calls", 0),
            "tool_calls": a.get("tool_calls", 0), "tools": a.get("tools", {}),
            "seconds": result.get("_seconds"), "reply": (result.get("result") or "").strip()[-200:],
            "subtype": result.get("subtype"), "cost_usd": round(cost, 4),
            "context_end": a.get("context_end", 0),
            "input_by": a.get("input_by", {}), "output_by": a.get("output_by", {}),
            "context_end_by": a.get("context_end_by", {}),
            "source_tokens": source_tokens(trial.RUNS / run / f"m{k}"),
        }
    problems = trial.audit(run, path)
    return {"run": run, "project": meta["project"], "cell": cell_of(meta), "language": meta["language"], "model": meta["model"],
            "reference": meta.get("reference"), "milestones": milestones,
            "compactions": analysis["compactions"], "anomalies": analysis["anomalies"],
            "audit": problems, "per_call": analysis["per_call"]}


def cell_table(runs: list[dict]) -> list[dict]:
    cells = defaultdict(list)
    for r in runs:
        cells[r["cell"]].append(r)
    rows = []
    for cell, rs in sorted(cells.items()):
        ms = [m for r in rs for m in r["milestones"].values()]
        tokens = sum(m["tokens"] for m in ms)
        accepted = sum(m["accepted"] for m in ms)
        inputs = Counter()
        outputs = Counter()
        for m in ms:
            inputs.update(m["input_by"])
            outputs.update(m["output_by"])
        total_in = sum(inputs.values()) or 1
        rows.append({
            "cell": cell, "runs": len(rs), "milestones": len(ms), "accepted": accepted,
            "tokens": tokens, "tokens_per_accepted": tokens / accepted if accepted else None,
            "per_run_tokens_per_accepted": [
                sum(m["tokens"] for m in r["milestones"].values())
                / max(1, sum(m["accepted"] for m in r["milestones"].values())) for r in rs],
            "output": sum(m["output"] for m in ms), "thinking": sum(m["thinking"] for m in ms),
            "cache_read": sum(m["cache_read"] for m in ms), "cache_write": sum(m["cache_write"] for m in ms),
            "calls": sum(m["calls"] for m in ms), "tool_calls": sum(m["tool_calls"] for m in ms),
            "seconds": sum(m["seconds"] or 0 for m in ms),
            "cost_usd": sum(m["cost_usd"] or 0 for m in ms),
            "input_share": {k: round(100 * v / total_in, 1) for k, v in inputs.most_common()},
            "output_by": dict(outputs.most_common()),
            "final_source_tokens": [r["milestones"][max(r["milestones"])]["source_tokens"] for r in rs if r["milestones"]],
        })
    return rows


def markdown(runs: list[dict], cells: list[dict]) -> str:
    out = ["| cell | runs | accepted | tokens | per accepted | output | thinking | calls | tool calls | minutes | cost USD |",
           "|---|---|---|---|---|---|---|---|---|---|---|"]
    for c in cells:
        per = f"{c['tokens_per_accepted']:,.0f}" if c["tokens_per_accepted"] else "-"
        out.append(f"| {c['cell']} | {c['runs']} | {c['accepted']}/{c['milestones']} | {c['tokens']:,} | {per} | "
                   f"{c['output']:,} | {c['thinking']:,} | {c['calls']} | {c['tool_calls']} | "
                   f"{c['seconds'] / 60:.0f} | {c['cost_usd']:.2f} |")
    out += ["", "| run | cell | m1 | m2 | m3 | m4 | tokens | audit |", "|---|---|---|---|---|---|---|---|"]
    for r in runs:
        cols = []
        for k in (1, 2, 3, 4):
            m = r["milestones"].get(k)
            cols.append("-" if not m else f"{m['passed']}/{m['cases']} {m['tokens'] / 1000:.0f}k")
        total = sum(m["tokens"] for m in r["milestones"].values())
        out.append(f"| {r['run']} | {r['cell']} | {' | '.join(cols)} | {total:,} | {len(r['audit'])} |")
    out += ["", "Input share by category (% of all input tokens):", ""]
    for c in cells:
        out.append(f"- {c['cell']}: " + ", ".join(f"{k} {v}%" for k, v in c["input_share"].items()))
    return "\n".join(out) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("runs", nargs="*")
    parser.add_argument("--json", type=Path)
    parser.add_argument("--markdown", type=Path)
    args = parser.parse_args()
    names = args.runs or sorted(p.name for p in trial.RUNS.iterdir() if (p / "meta.json").exists())
    runs = [s for s in (run_summary(n) for n in names) if s]
    cells = cell_table(runs)
    text = markdown(runs, cells)
    print(text)
    if args.markdown:
        args.markdown.write_text(text, encoding="utf-8")
    if args.json:
        args.json.write_text(json.dumps({"runs": runs, "cells": cells}, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
