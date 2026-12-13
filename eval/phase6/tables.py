"""Tables for the Phase 6 report, from summarize.py's JSON.

Usage: python tables.py ALL.json [--project laps|budget]
"""
from __future__ import annotations

import argparse
import json
import statistics
from collections import Counter, defaultdict

ORDER = ["S-th", "S-tq", "S-rs", "S-py", "H-th", "H-rs", "H-py"]
NAMES = {"th": "Thorn", "tq": "Thorn, short reference", "rs": "Rust", "py": "Python"}
CATS = ["harness", "brief", "reference", "source_read", "source_written", "commands",
        "build_test_ok", "build_test_fail", "tool_other", "reasoning", "text", "compacted"]


def label(cell: str) -> str:
    model = {"S": "Sonnet", "H": "Haiku"}[cell[0]]
    return f"{model}, {NAMES[cell[2:]]}"


def k(n: float) -> str:
    return f"{n / 1000:,.0f}k"


def group(runs: list[dict], project: str) -> dict[str, list[dict]]:
    cells = defaultdict(list)
    for r in runs:
        if r.get("project", "laps") == project:
            cells[r["cell"]].append(r)
    return {c: cells[c] for c in ORDER if c in cells}


def totals(r: dict) -> dict:
    ms = list(r["milestones"].values())
    out = Counter()
    for m in ms:
        for key in ("tokens", "input", "output", "thinking", "cache_read", "cache_write", "uncached",
                    "calls", "tool_calls", "cost_usd", "passed", "cases"):
            out[key] += m.get(key) or 0
        out["seconds"] += m.get("seconds") or 0
        out["accepted"] += bool(m["accepted"])
        out["milestones"] += 1
    out["final_source"] = ms[-1]["source_tokens"] if ms else 0
    return out


def main_table(cells: dict[str, list[dict]]) -> str:
    rows = ["| cell | runs | accepted milestones | hidden cases | tokens per accepted milestone | range over runs | mean tokens per run | output (thinking) per run | calls per run | minutes per run | cost per run |",
            "|---|---|---|---|---|---|---|---|---|---|---|"]
    per_accepted = {}
    for cell, rs in cells.items():
        t = [totals(r) for r in rs]
        tokens = sum(x["tokens"] for x in t)
        accepted = sum(x["accepted"] for x in t)
        per_accepted[cell] = tokens / accepted if accepted else float("nan")
        per_run = [x["tokens"] / max(1, x["accepted"]) for x in t]
        n = len(rs)
        rows.append(
            f"| {label(cell)} | {n} | {accepted}/{sum(x['milestones'] for x in t)} | "
            f"{sum(x['passed'] for x in t)}/{sum(x['cases'] for x in t)} | **{k(per_accepted[cell])}** | "
            f"{k(min(per_run))}–{k(max(per_run))} | {k(tokens / n)} | "
            f"{k(sum(x['output'] for x in t) / n)} ({k(sum(x['thinking'] for x in t) / n)}) | "
            f"{sum(x['calls'] for x in t) / n:.0f} | {sum(x['seconds'] for x in t) / n / 60:.1f} | "
            f"${sum(x['cost_usd'] for x in t) / n:.2f} |")
    return "\n".join(rows), per_accepted


def ratios(per_accepted: dict[str, float]) -> str:
    lines = []
    for model in ("S", "H"):
        rs, py = per_accepted.get(f"{model}-rs"), per_accepted.get(f"{model}-py")
        for th in ("th", "tq"):
            v = per_accepted.get(f"{model}-{th}")
            if v and rs and py:
                lines.append(f"- {label(f'{model}-{th}')}: {v / rs:.2f}× Rust, {v / py:.2f}× Python")
    return "\n".join(lines)


def without_reference(cells: dict[str, list[dict]], per_accepted: dict[str, float]) -> str:
    """Subtract only the estimated reference category; hold the observed behavior fixed."""
    rows = ["| cell | per accepted milestone | without the reference | reference share | calls per run | vs Rust | vs Python |",
            "|---|---|---|---|---|---|---|"]
    for cell, rs in cells.items():
        if cell[2:] not in ("th", "tq"):
            continue
        ms = [m for r in rs for m in r["milestones"].values()]
        tokens = sum(m["tokens"] for m in ms)
        ref = sum(m["input_by"].get("reference", 0) for m in ms)
        accepted = sum(bool(m["accepted"]) for m in ms) or 1
        without = (tokens - ref) / accepted
        def versus(other: float | None) -> str:
            return f"{tokens / accepted / other:.2f}× → {without / other:.2f}×" if other else "–"
        rust, python = per_accepted.get(f"{cell[0]}-rs"), per_accepted.get(f"{cell[0]}-py")
        rows.append(f"| {label(cell)} | {k(tokens / accepted)} | {k(without)} | {100 * ref / tokens:.0f}% | "
                    f"{sum(m['calls'] for m in ms) / len(rs):.0f} | {versus(rust)} | {versus(python)} |")
    return "\n".join(rows)


def composition(cells: dict[str, list[dict]]) -> str:
    present = [c for c in CATS if any(m["input_by"].get(c) for rs in cells.values() for r in rs for m in r["milestones"].values())]
    head = "| cell | " + " | ".join(present) + " |"
    rows = [head, "|---" * (len(present) + 1) + "|"]
    for cell, rs in cells.items():
        acc = Counter()
        for r in rs:
            for m in r["milestones"].values():
                acc.update(m["input_by"])
        total = sum(acc.values()) or 1
        rows.append(f"| {label(cell)} | " + " | ".join(
            f"{k(acc[c] / len(rs))} ({100 * acc[c] / total:.0f}%)" for c in present) + " |")
    return "\n".join(rows)


def in_context(cells: dict[str, list[dict]]) -> str:
    """What the context holds at the end of the session: each piece counted once."""
    present = [c for c in CATS if any((r["milestones"][max(r["milestones"])]["context_end_by"]).get(c) for rs in cells.values() for r in rs if r["milestones"])]
    rows = ["| cell | context at end | " + " | ".join(present) + " |", "|---" * (len(present) + 2) + "|"]
    for cell, rs in cells.items():
        acc = Counter()
        ends = []
        for r in rs:
            last = r["milestones"][max(r["milestones"])]
            acc.update(last["context_end_by"])
            ends.append(last["context_end"])
        n = len(rs)
        rows.append(f"| {label(cell)} | {k(sum(ends) / n)} | " + " | ".join(f"{k(acc[c] / n)}" for c in present) + " |")
    return "\n".join(rows)


def outputs(cells: dict[str, list[dict]]) -> str:
    cats = ["source_written", "reasoning", "commands", "text"]
    rows = ["| cell | " + " | ".join(cats) + " | output per run |", "|---" * (len(cats) + 2) + "|"]
    for cell, rs in cells.items():
        acc = Counter()
        for r in rs:
            for m in r["milestones"].values():
                acc.update(m["output_by"])
        n = len(rs)
        total = sum(acc.values()) or 1
        rows.append(f"| {label(cell)} | " + " | ".join(f"{k(acc[c] / n)} ({100 * acc[c] / total:.0f}%)" for c in cats)
                    + f" | {k(total / n)} |")
    return "\n".join(rows)


def curve(cells: dict[str, list[dict]]) -> str:
    ks = sorted({key for rs in cells.values() for r in rs for key in r["milestones"]}, key=int)
    rows = ["| cell | " + " | ".join(f"m{key}" for key in ks) + " |", "|---" * (len(ks) + 1) + "|"]
    for cell, rs in cells.items():
        cols = []
        for key in ks:
            ms = [r["milestones"][key] for r in rs if key in r["milestones"]]
            acc = sum(m["accepted"] for m in ms)
            cols.append(f"{k(statistics.mean(m['tokens'] for m in ms))} ({acc}/{len(ms)})")
        rows.append(f"| {label(cell)} | " + " | ".join(cols) + " |")
    return "\n".join(rows)


def cumulative(cells: dict[str, list[dict]]) -> str:
    """Running ratio of sums, including tokens spent on unaccepted work."""
    keys = sorted({k for rs in cells.values() for r in rs for k in r["milestones"]}, key=int)
    rows = ["| cell | " + " | ".join(f"through m{key}" for key in keys) + " |",
            "|---" * (len(keys) + 1) + "|"]
    for cell, rs in cells.items():
        cols = []
        tokens = accepted = 0
        for key in keys:
            for r in rs:
                m = r["milestones"].get(key)
                if m:
                    tokens += m["tokens"]
                    accepted += m["accepted"]
            cols.append(k(tokens / accepted) if accepted else "n/a")
        rows.append(f"| {label(cell)} | " + " | ".join(cols) + " |")
    return "\n".join(rows)


KNOWN_TOOLS = ["Bash", "Read", "Edit", "Write", "Grep", "Glob"]


def tool_counts(m: dict) -> Counter:
    """Tool calls by name; a call to a tool that does not exist counts as other."""
    out = Counter()
    for name, n in m["tools"].items():
        out[name if name in KNOWN_TOOLS else "other"] += n
    return out


def tools(cells: dict[str, list[dict]]) -> str:
    names = Counter()
    for rs in cells.values():
        for r in rs:
            for m in r["milestones"].values():
                names.update(tool_counts(m))
    order = [n for n in KNOWN_TOOLS + ["other"] if names[n]]
    rows = ["| cell | " + " | ".join(order) + " | final source |", "|---" * (len(order) + 2) + "|"]
    for cell, rs in cells.items():
        acc = Counter()
        for r in rs:
            for m in r["milestones"].values():
                acc.update(tool_counts(m))
        n = len(rs)
        src = statistics.mean(totals(r)["final_source"] for r in rs)
        rows.append(f"| {label(cell)} | " + " | ".join(f"{acc[t] / n:.1f}" for t in order) + f" | {k(src)} |")
    return "\n".join(rows)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("data")
    parser.add_argument("--project", default="laps")
    args = parser.parse_args()
    data = json.load(open(args.data, encoding="utf-8"))
    cells = group(data["runs"], args.project)
    table, per_accepted = main_table(cells)
    print("## Main\n\n" + table + "\n\n" + ratios(per_accepted))
    print("\n## Without the reference\n\n" + without_reference(cells, per_accepted))
    print("\n## Input by category, per run (share of input)\n\n" + composition(cells))
    print("\n## Context at the end of the session, per run\n\n" + in_context(cells))
    print("\n## Output by category, per run\n\n" + outputs(cells))
    print("\n## Tokens per milestone, mean per run (accepted/runs)\n\n" + curve(cells))
    print("\n## Cumulative tokens per accepted milestone\n\n" + cumulative(cells))
    print("\n## Tool calls per run, and final source size (o200k)\n\n" + tools(cells))


if __name__ == "__main__":
    main()
