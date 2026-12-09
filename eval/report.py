"""Analyze a complete real transcript grid. No implicit failed-task exclusion or imputation."""

from __future__ import annotations
import argparse
import collections
import json
import math
import random
from pathlib import Path
from adapters import parse_usage
from experiment import BASE, Corpus, LANGS, PROTOCOL, nonneg, schedule
from run import cell_id, MARK, validate


def row_from_events(events, cell, model, max_attempts):
    if (
        not events
        or events[0].get("event") != "start"
        or events[0].get("cell") != list(cell)
        or events[-1].get("event") != "finish"
    ):
        raise ValueError("incomplete or mismatched cell")
    end = events[-1]
    a = end["attempt"]
    statuses = [v for v in events if v["event"] == "visible"]
    responses = [v for v in events if v["event"] == "response"]
    if not 1 <= a <= max_attempts or len(statuses) != a:
        raise ValueError("attempt budget or visible result mismatch")
    if [x["event"] for x in events] != ["start"] + ["request", "response", "visible"] * a + [
        "finish"
    ]:
        raise ValueError("noncanonical event sequence")
    indices = list(range(1, a + 1))
    if any(
        [e["attempt"] for e in events if e["event"] == tag] != indices
        for tag in ("request", "response", "visible")
    ):
        raise ValueError("noncontiguous attempt numbers")
    if any(s["status"] == "pass" for s in statuses[:-1]) or (statuses[-1]["status"] == "pass") != (
        end["stage"] == "hidden"
    ):
        raise ValueError("hidden retry or invalid stop")
    if end["stage"] == "visible" and (
        a != max_attempts or statuses[-1]["status"] != end["status"]
    ):
        raise ValueError("early censoring")
    if type(end["ok"]) is not bool or end["ok"] != (end["status"] == "pass"):
        raise ValueError("conflicting grade")
    row = {
        "task": cell[0],
        "lang": cell[1],
        "model": cell[2],
        "rep": cell[3],
        "category": events[0]["category"],
        "group": events[0]["group"],
        "n": a,
        "ok": end["ok"],
        "outcome": end["status"],
        "stage": end["stage"],
        "first": end["ok"] and a == 1,
        "input": 0,
        "output": 0,
        "spec": 0,
        "cached": 0,
        "uncached_spec_min": 0,
        "uncached_spec_max": 0,
        "failures": [s["status"] for s in statuses if s["status"] != "pass"]
        + ([end["status"]] if end["stage"] == "hidden" and not end["ok"] else []),
        "ids": [],
    }
    for ev in responses:
        if ev.get("model") != model or not ev.get("response_id"):
            raise ValueError("unmatched response provenance")
        row["ids"].append(ev["response_id"])
        u = ev["usage"]
        i, o, c, s = u["input"], u["output"], u["cached_input"], ev["spec_marginal"]
        if (
            any(not nonneg(v) for v in (i, o, s))
            or s > i
            or i != ev["native_input_count"]
            or (cell[1] != "th" and s)
        ):
            raise ValueError("incorrect usage record")
        if c is not None and (not nonneg(c) or c > i):
            raise ValueError("invalid cache count")
        row["input"] += i
        row["output"] += o
        row["spec"] += s
        if row["cached"] is None or c is None:
            row["cached"] = row["uncached_spec_min"] = row["uncached_spec_max"] = None
        else:
            row["cached"] += c
            row["uncached_spec_min"] += max(0, s - c)
            row["uncached_spec_max"] += min(s, i - c)
    return row


def check_wire(wire, events, kind):
    """Independently reconcile every generation with the provider and both native count calls."""
    requests = [e for e in events if e["event"] == "request"]
    answers = [e for e in events if e["event"] == "response"]
    j = 0

    def pair():
        nonlocal j
        if j + 2 > len(wire):
            raise ValueError("missing private HTTP exchange")
        q, r = wire[j : j + 2]
        j += 2
        if (
            q["event"] != "http_request"
            or r["event"] != "http_response"
            or q["endpoint"] != r["endpoint"]
        ):
            raise ValueError("incomplete private HTTP exchange")
        return q["endpoint"], q["body"], r["body"]

    count_path = "/responses/input_tokens" if kind == "responses" else "/tokenize"
    count_key = "input_tokens" if kind == "responses" else "count"
    in_key = "input" if kind == "responses" else "messages"
    for req, ans in zip(requests, answers, strict=True):
        ep, q, r = pair()
        ms = req["messages"]
        if ep != count_path or q[in_key] != ms or r[count_key] != ans["native_input_count"]:
            raise ValueError("native count/request mismatch")
        marginal = 0
        if ms[0]["content"] != BASE:
            ep, q, r = pair()
            trim = [{**ms[0], "content": BASE}, *ms[1:]]
            if ep != count_path or q[in_key] != trim:
                raise ValueError("spec counterfactual mismatch")
            marginal = ans["native_input_count"] - r[count_key]
        ep, q, r = pair()
        native = parse_usage(r["usage"], kind)
        if ep != ("/responses" if kind == "responses" else "/chat/completions") or q[in_key] != ms:
            raise ValueError("generation prompt differs from log")
        if kind == "responses":
            out = "".join(
                part.get("text", "")
                for item in r.get("output", [])
                if item.get("type") == "message"
                for part in item.get("content", [])
                if part.get("type") == "output_text"
            )
        else:
            out = r["choices"][0]["message"].get("content") or ""
        if (
            native != ans["usage"]
            or native["cached_input"] is None
            or r["usage"] != ans["native_usage"]
            or (r["id"], r["model"], out, marginal)
            != (ans["response_id"], ans["model"], ans["text"], ans["spec_marginal"])
        ):
            raise ValueError("recorded reply does not match native evidence")
    if j != len(wire):
        raise ValueError("unaccounted private HTTP exchanges")


def read(root, corpus):
    study = json.loads((root / "study.json").read_text("utf-8"))
    if study["protocol"] != PROTOCOL or study["corpus"] != MARK:
        raise ValueError("cannot score an unknown protocol, corpus or synthetic run")
    config = study["config"]
    p = validate(config)
    models = {x["id"]: x["model"] for x in config["models"]}
    expected = study["expected_cells"]
    if (
        study["language"] != config["language_revision"]
        or [
            list(e)
            for e in schedule(corpus, config["split"], list(models), p["repeats"], p["seed"])
        ]
        != expected
    ):
        raise ValueError("header differs from frozen corpus/schedule")
    kinds = {x["id"]: x["kind"] for x in config["models"]}
    tasks = {cell[0] for cell in expected}
    grid = {
        (t, lang, m, r)
        for t in tasks
        for lang in LANGS
        for m in models
        for r in range(p["repeats"])
    }
    if (
        len(expected) != len(grid)
        or set(map(tuple, expected)) != grid
        or len(tasks) != (20 if config["split"] == "dev" else 10)
    ):
        raise ValueError("unbalanced design header")
    files = {v.stem: v for v in (root / "cells").glob("*.jsonl")}
    if files.keys() != {cell_id(e) for e in expected} or files.keys() != {
        v.stem for v in (root / "wire").glob("*.jsonl")
    }:
        raise ValueError(
            "missing or extra trials or native transcripts; do not publish a partial scoreboard"
        )
    out = []
    ids = set()
    for e in expected:
        events = [json.loads(s) for s in files[cell_id(e)].read_text("utf-8").splitlines()]
        row = row_from_events(events, e, models[e[2]], p["attempts"])
        meta = corpus.rows[e[0]]
        if (row["group"], row["category"]) != (meta["group"], meta["category"]):
            raise ValueError("trial group differs from frozen manifest")
        check_wire(
            [
                json.loads(line)
                for line in (root / "wire" / (cell_id(e) + ".jsonl"))
                .read_text("utf-8")
                .splitlines()
            ],
            events,
            kinds[e[2]],
        )
        if any((e[2], k) in ids for k in row["ids"]) or len(set(row["ids"])) != len(row["ids"]):
            raise ValueError("a response was counted twice")
        ids.update((e[2], k) for k in row["ids"])
        out.append(row)
    return study, out


def ratio(a, b):
    return a / b if b else None


def metrics(rows):
    success = [r for r in rows if r["ok"]]
    n = len(rows)
    s = len(success)
    i = sum(r["input"] for r in rows)
    o = sum(r["output"] for r in rows)
    spec = sum(r["spec"] for r in rows)
    cached = None if any(r["cached"] is None for r in rows) else sum(r["cached"] for r in rows)

    def maybe(k):
        return None if cached is None else ratio(sum(r[k] for r in rows), i - cached + o)

    result = {
        "pass1": ratio(sum(r["first"] for r in rows), n),
        "pass_budget": ratio(s, n),
        "input_all_per_correct": ratio(i, s),
        "output_all_per_correct": ratio(o, s),
        "all_tokens_per_correct": ratio(i + o, s),
        "input_success_only": ratio(sum(r["input"] for r in success), s),
        "output_success_only": ratio(sum(r["output"] for r in success), s),
        "success_only_tokens": ratio(sum(r["input"] + r["output"] for r in success), s),
        "mean_attempts": ratio(sum(r["n"] for r in rows), n),
        "spec_fraction_no_discount": ratio(spec, i + o),
        "observed_cached_fraction_input": ratio(cached, i) if cached is not None else None,
        "spec_fraction_uncached_min": maybe("uncached_spec_min"),
        "spec_fraction_uncached_max": maybe("uncached_spec_max"),
    }
    failures = collections.Counter(r["outcome"] for r in rows if not r["ok"])
    for cls in (
        "syntax",
        "type",
        "compile_other",
        "runtime",
        "wrong_output",
        "timeout",
        "output_limit",
        "format",
        "refusal",
        "truncated",
    ):
        result["final_" + cls + "_rate"] = ratio(failures[cls], n)
    return result


def sample_structure(rows):
    levels = {}
    for r in rows:
        cat = levels.setdefault(r["category"], {})
        grp = cat.setdefault(r["group"], {})
        grp.setdefault(r["task"], {}).setdefault(r["rep"], []).append(r)
    # One family with repeated variants is NOT two independent families.
    n_groups = sum(len(x) for x in levels.values())

    def draw(rng):
        out = []
        for groups in levels.values():
            keys = list(groups)
            for k in rng.choices(keys, k=len(keys)):
                for trial in groups[k].values():
                    reps = list(trial)
                    for rep in rng.choices(reps, k=len(reps)):
                        out.extend(trial[rep])
        return out

    return n_groups, draw


def pct(data, p):
    z = (len(data) - 1) * p
    j = int(z)
    return data[j] + (z - j) * (data[min(j + 1, len(data) - 1)] - data[j])


def intervals(rows, fn, nboot, seed):
    center = fn(rows)
    n, draw = sample_structure(rows)
    rng = random.Random(seed)
    samples = {k: [] for k in center}
    if n >= 2:
        for _ in range(nboot):
            values = fn(draw(rng))
            for k, v in values.items():
                if v is not None and math.isfinite(v):
                    samples[k].append(v)
    out = {}
    for k, v in center.items():
        vals = sorted(samples[k])
        ci = (
            [pct(vals, 0.025), pct(vals, 0.975)]
            if len(vals) >= 0.95 * nboot and v is not None
            else None
        )
        method = "paired percentile bootstrap" if ci is not None else "not estimable"
        if ci is not None and vals[0] == vals[-1]:
            if k in ("pass1", "pass_budget") or k.startswith("final_"):
                # An all-pass/zero-failure sample does not imply a population rate of 100%/zero.
                weights = collections.Counter((r["category"], r["group"]) for r in rows)
                radius = math.sqrt(
                    0.5 * math.log(40) * sum((w / len(rows)) ** 2 for w in weights.values())
                )
                ci = [max(0.0, v - radius), min(1.0, v + radius)]
                method = "bounded independent-family Hoeffding interval"
            else:
                ci = None
                method = "degenerate resamples; no uncertainty estimate"
        out[k] = {
            "estimate": v,
            "ci95": ci,
            "method": method,
            "finite_draws": len(vals),
            "independent_families": n,
        }
    return out


def summarize(rows, nboot=2000):
    if nboot < 20:
        raise ValueError("at least 20 bootstrap resamples")
    result = {}
    for model in sorted({r["model"] for r in rows}):
        mr = [r for r in rows if r["model"] == model]
        result[model] = {}
        for cat in ["all", *sorted({r["category"] for r in mr})]:
            pool = [r for r in mr if cat == "all" or r["category"] == cat]
            table = {}
            paired = {}
            for lang in LANGS:
                group = [r for r in pool if r["lang"] == lang]
                table[lang] = {
                    "trials": len(group),
                    "successes": sum(r["ok"] for r in group),
                    "total_input": sum(r["input"] for r in group),
                    "total_output": sum(r["output"] for r in group),
                    "failed_attempt_classes": dict(
                        collections.Counter(x for r in group for x in r["failures"])
                    ),
                    "final_failure_classes": dict(
                        collections.Counter(r["outcome"] for r in group if not r["ok"])
                    ),
                    "metrics": intervals(group, metrics, nboot, "harbor-v1/" + model + "/" + cat),
                }
            for lang in LANGS:
                if lang == "th":
                    continue
                joined = [r for r in pool if r["lang"] in ("th", lang)]

                def difference(rs):
                    a = metrics([r for r in rs if r["lang"] == "th"])
                    b = metrics([r for r in rs if r["lang"] == lang])
                    x, y = a["all_tokens_per_correct"], b["all_tokens_per_correct"]
                    return {
                        "thorn_to_baseline_token_ratio": None
                        if x is None or y is None
                        else ratio(x, y),
                        "pass_rate_difference": a["pass_budget"] - b["pass_budget"],
                    }

                paired[lang] = intervals(joined, difference, nboot, "paired/" + model + "/" + cat)
            result[model][cat] = {"languages": table, "paired_vs_thorn": paired}
    return result


def markdown(study, result):
    def label(x):
        return "not estimable" if x is None else f"{x:,.2f}"

    out = [
        f"# Agent evaluation: {study['config']['split']}",
        "",
        f"Language commit: {study['language']}. Corpus: {study['corpus']}.",
        "",
        "Headline cost charges every enrolled trial, including failures. Success-only costs are separate in the JSON. Intervals are paired, category-stratified hierarchical percentile bootstraps, not claims about all future models or programs.",
        "",
    ]
    for model, cats in result.items():
        out.extend(
            [
                "## " + model,
                "",
                "| Language | Correct / enrolled | First try | Within budget | All tokens / correct |",
                "|---|---:|---:|---:|---:|",
            ]
        )
        for lang, table in cats["all"]["languages"].items():
            m = table["metrics"]
            out.append(
                f"| {LANGS[lang]} | {table['successes']} / {table['trials']} | {label(m['pass1']['estimate'])} | {label(m['pass_budget']['estimate'])} | {label(m['all_tokens_per_correct']['estimate'])} |"
            )
        out.extend(["", "Paired ratios (Thorn / baseline; lower favors Thorn):"])
        for lang, v in cats["all"]["paired_vs_thorn"].items():
            z = v["thorn_to_baseline_token_ratio"]
            ci = z["ci95"]
            direction = (
                "insufficient evidence"
                if not ci or ci[0] <= 1 <= ci[1]
                else "lower cost for Thorn"
                if ci[1] < 1
                else "higher cost for Thorn"
            )
            out.append(
                f"- {LANGS[lang]}: {label(z['estimate'])}, 95% CI {('[' + label(ci[0]) + ', ' + label(ci[1]) + ']') if ci else 'not estimable'}; {direction}."
            )
        out.append("")
    out.append(
        "Machine-readable results give categories, cache attribution bounds, native input/output, attempts, class counts, and intervals. No cached token or reasoning token was added twice. Inspect raw private transcripts before any publication."
    )
    return "\n".join(out) + "\n"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("run", type=Path)
    p.add_argument("--corpus", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    study, rows = read(args.run, Corpus(args.corpus, MARK))
    result = summarize(rows)
    args.out.mkdir(parents=True, exist_ok=False)
    (args.out / "summary.json").write_text(
        json.dumps(result, indent=2, allow_nan=False) + "\n", "utf-8"
    )
    (args.out / "agent-eval.md").write_text(markdown(study, result), "utf-8")


if __name__ == "__main__":
    main()
