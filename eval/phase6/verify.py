"""Cross-check this published Phase 6 data release without any model calls.

python verify.py [--source-tokens]     # optional o200k check: bench/requirements.txt
Only the public summaries, result files, grades and snapshots are needed.
This verifies arithmetic, not the contents of unpublished transcripts.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
from collections import Counter
from pathlib import Path

import summarize

HERE = Path(__file__).resolve().parent
USAGE = {"uncached": "inputTokens", "cache_read": "cacheReadInputTokens",
         "cache_write": "cacheCreationInputTokens", "output": "outputTokens",
         "thinking": "thinkingTokens"}


def require(condition: bool, where: str) -> None:
    if not condition:
        raise SystemExit(f"evidence mismatch: {where}")


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def verify_run(run: dict, project: str, source_tokens: bool) -> Counter:
    name = run["run"]
    directory = HERE / "runs" / name
    meta = load(directory / "meta.json")
    milestones = run["milestones"]
    keys = [str(k) for k in range(1, 5 if project == "laps" else 4)]
    require(all(meta[f] == run[f] for f in ("run", "project", "language", "reference", "model"))
            and run["project"] == project and run["cell"] == summarize.cell_of(meta), name)
    require(list(milestones) == keys and len(meta["sessions"]) == len(keys)
            and len(set(meta["sessions"])) == 1, f"{name} continuity")
    calls = run["per_call"]
    require([c["i"] for c in calls] == list(range(1, len(calls) + 1))
            and [str(c["m"]) for c in calls] == [k for k in keys for _ in range(milestones[k]["calls"])],
            f"{name} call sequence")
    total = Counter()
    previous = 0.0
    for key, m in milestones.items():
        tag = f"{name} m{key}"
        snap = directory / "snapshots" / f"m{key}"
        require(snap.is_dir(), f"{tag} snapshot")
        if source_tokens:
            require(summarize.source_tokens(snap) == m["source_tokens"], f"{tag} source size")
        grade = load(directory / f"grade-m{key}.json")
        suite = load(HERE / project / "hidden" / f"m{key}.json")
        ids = {case["id"] for case in suite}
        require(len(ids) == len(suite) == grade["cases"] == m["cases"]
                and set(grade["failures"]) <= ids
                and m["passed"] == grade["passed"] == len(ids) - len(grade["failures"])
                and m["accepted"] == (grade["built"] and not grade["failures"]), f"{tag} grade")
        subset = [c for c in calls if c["m"] == int(key)]
        tools = Counter(t for c in subset for t in c["tools"])
        require(tools == m["tools"] and tools.total() == m["tool_calls"], f"{tag} tools")
        for c in subset:
            require(c["ctx"] >= c["cw"] + c["cr"] and 0 <= c["think"] <= c["out"]
                    and 2 * abs(sum(c["by"].values()) - c["ctx"]) <= len(c["by"]),
                    f"{tag} call {c['i']}")
        for field, code in (("input", "ctx"), ("output", "out"), ("thinking", "think"),
                            ("cache_read", "cr"), ("cache_write", "cw")):
            require(sum(c[code] for c in subset) == m[field], f"{tag} {field}")
        require(m["input"] == m["uncached"] + m["cache_read"] + m["cache_write"]
                and m["tokens"] == m["input"] + m["output"], f"{tag} tokens")
        for field in ("input", "output"):
            by = m[field + "_by"]
            require(2 * abs(sum(by.values()) - m[field]) <= len(by), f"{tag} {field} split")
        # Per-call and per-milestone category sums were rounded separately.
        for category in set(m["input_by"]).union(*(c["by"] for c in subset)):
            allocated = sum(c["by"].get(category, 0) for c in subset)
            require(2 * abs(allocated - m["input_by"].get(category, 0)) <= len(subset) + 1,
                    f"{tag} {category} attribution")
        require(m["context_end"] == subset[-1]["ctx"] and m["context_end_by"] == subset[-1]["by"],
                f"{tag} final context")
        for field in ("input", *USAGE, "calls", "tokens", "cases", "passed", "accepted"):
            total[field] += m[field]
        # A background result can make top-level usage cover only the final part
        # of a milestone. Reconcile every field with the cumulative model ledger.
        result = load(directory / f"m{key}.result.json")
        model = f"claude-{run['model']}-5-5"
        require(list(result["modelUsage"]) == [model], f"{tag} model")
        usage = result["modelUsage"][model]
        for field, native in USAGE.items():
            require(total[field] == usage[native], f"{tag} cumulative {field}")
        price = result["total_cost_usd"]
        require(math.isclose(price, usage["costUSD"]) and round(price - previous, 4) == m["cost_usd"],
                f"{tag} list-price estimate")
        previous = price
        total["milestones"] += 1
    return total


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-tokens", action="store_true")
    args = parser.parse_args()
    for filename, count in (("manifest.sha256", 139), ("manifest-budget.sha256", 86)):
        lines = (HERE / filename).read_text(encoding="utf-8").splitlines()
        require(len(lines) == count, filename)
        for line in lines:
            digest, path = line.split(maxsplit=1)
            path = path.removeprefix("*")
            require(hashlib.sha256((HERE / path).read_bytes()).hexdigest() == digest, path)
    total = Counter()
    names = set()
    for project in ("laps", "budget"):
        data = load(HERE / "results" / f"{project}.json")
        for run in data["runs"]:
            require(run["run"] not in names, "duplicate run")
            names.add(run["run"])
            total.update(verify_run(run, project, args.source_tokens))
        require(summarize.cell_table(data["runs"]) == data["cells"], f"{project} cell summaries")
    require(names == {f"r{i:02}" for i in range(1, 45)}, "run set")
    print(f"{len(names)} sessions, {total['calls']:,} calls, {total['tokens']:,} native tokens; "
          f"{total['accepted']}/{total['milestones']} milestones, "
          f"{total['passed']:,}/{total['cases']:,} cases passed")


if __name__ == "__main__":
    main()
