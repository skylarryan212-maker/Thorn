"""Attribute a Claude Code session's tokens to what filled its context.

Reads one session transcript (.jsonl). For every API call it takes the usage the API
reported: context size (uncached + cache-write + cache-read input) and output (thinking counted
separately). The attribution model assumes context is append-only between compactions, and every earlier output
block, thinking included, is sent again on later calls. So the growth from one call to the next
is the previous call's output plus whatever arrived since (tool results, prompts, harness
reminders). Usage differences are observed; the composition of that growth is estimated using
o200k counts and the heuristics below. Each piece gets a category, and the report gives, per milestone:

- calls, tool calls by tool, wall time
- input tokens (cache reads, cache writes, uncached), output tokens (thinking, other)
- the context at the end of the milestone, by category
- cumulative input by category: how many tokens each kind of content cost across all the calls
  that re-read it

Usage: python analyze.py TRANSCRIPT.jsonl [--reference THORN.md] [--harness N] [--json OUT]
For study attribution pass the actual reference, as summarize.py does. Without it,
this standalone CLI falls back to file-based classification.
"""
from __future__ import annotations

import argparse
import json
import re
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from datetime import datetime
from functools import cache
from pathlib import Path

CATEGORIES = (
    "harness",        # system prompt, tool definitions, Claude Code reminders and instructions
    "brief",          # the session brief and milestone messages
    "reference",      # reading the language reference (THORN.md)
    "source_read",    # reading project files: code, tests, README, fixtures, grep results
    "source_written", # code and text the agent wrote (Write/Edit inputs, heredocs)
    "commands",       # other tool inputs: shell commands, paths, patterns
    "build_test_ok",  # output of builds, tests and runs that succeeded
    "build_test_fail",# output of builds, tests and runs that failed: compiler errors, test failures
    "tool_other",     # other tool output: listings, git, write confirmations
    "reasoning",      # thinking blocks
    "text",           # the agent's visible text
    "compacted",      # what remained after Claude Code compacted the context
)

BUILD_TEST = re.compile(
    r"\b(thorn\s+(run|test|build|check|fmt)|cargo\s+(build|test|run|check|clippy|fmt)|"
    r"python3?\s+-m\s+(laps|unittest|pytest)|pytest|rustc|target[\\/])"
)
READS = re.compile(r"(^|[\s;&|(])(cat|head|tail|sed|awk|grep|rg|less|more|type|Get-Content|Select-String|findstr|nl|wc|diff)\b")
FAILURE = re.compile(
    r"(error(\[E\d+\])?:|FAILED|FAIL\b|panicked|Traceback|AssertionError|failed|Exit code [1-9]|"
    r"test result: FAILED|errors? occurred|exited with code [1-9])"
)


@cache
def _encoder():
    import tiktoken

    return tiktoken.get_encoding("o200k_base")


def proxy(text: str) -> int:
    return len(_encoder().encode(text, disallowed_special=())) if text else 0


@dataclass
class Piece:
    category: str
    proxy: int
    tokens: float = 0.0


@dataclass
class Call:
    index: int
    milestone: int
    time: datetime | None
    context: int
    uncached: int
    cache_write: int
    cache_read: int
    output: int
    thinking: int
    tools: list[str] = field(default_factory=list)
    composition: dict = field(default_factory=dict)
    output_by: dict = field(default_factory=dict)


def text_of(content) -> str:
    if content is None:
        return ""
    if isinstance(content, str):
        return content
    parts = []
    for block in content:
        if isinstance(block, dict):
            if block.get("type") == "text":
                parts.append(block.get("text", ""))
            elif block.get("type") == "tool_result":
                parts.append(text_of(block.get("content")))
            elif block.get("type") == "image":
                parts.append("[image]")
        elif isinstance(block, str):
            parts.append(block)
    return "\n".join(parts)


def parse_time(value: str | None) -> datetime | None:
    if not value:
        return None
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


class Analyzer:
    def __init__(self, project_dir: str, harness: int | None, reference: str | None = None):
        self.project = project_dir.replace("\\", "/").lower().rstrip("/")
        self.harness_first = harness
        self.tool_inputs: dict[str, tuple[str, dict]] = {}
        # Lines of the language reference, to find its text inside any tool output
        self.reference_lines = {
            line.strip() for line in (reference or "").splitlines() if len(line.strip()) >= 12
        }

    def reference_share(self, text: str) -> float:
        """The share of the characters of TEXT in lines copied from the reference."""
        if not self.reference_lines or not text:
            return 0.0
        total = copied = 0
        for line in text.splitlines():
            bare = re.sub(r"^\s*\d+\t", "", line).strip()   # the Read tool numbers lines
            bare = re.sub(r"^(THORN\.md|\./THORN\.md)[:-]\d*[:-]?", "", bare).strip()  # grep prefixes
            total += len(line) + 1
            if bare in self.reference_lines:
                copied += len(line) + 1
        return copied / total if total else 0.0

    # ----- classification -------------------------------------------------------------
    def classify_tool_use(self, name: str, inp: dict) -> list[Piece]:
        if name in ("Write", "Edit", "MultiEdit", "NotebookEdit"):
            written = inp.get("content") or inp.get("new_string") or ""
            if name == "MultiEdit":
                written = "\n".join(e.get("new_string", "") for e in inp.get("edits", []))
            rest = json.dumps({k: v for k, v in inp.items() if k not in ("content", "new_string", "edits")})
            return [Piece("source_written", proxy(written)), Piece("commands", proxy(rest))]
        command = inp.get("command", "") if name in ("Bash", "PowerShell") else ""
        if command and "<<" in command and "\n" in command:
            return [Piece("source_written", proxy(json.dumps(inp)))]
        return [Piece("commands", proxy(json.dumps(inp)))]

    def classify_result(self, tool_use_id: str, content, is_error: bool) -> str:
        name, inp = self.tool_inputs.get(tool_use_id, ("?", {}))
        text = text_of(content)
        if name == "Read":
            path = str(inp.get("file_path", "")).replace("\\", "/").lower()
            return "reference" if path.endswith("thorn.md") or "thorn-quick" in path else "source_read"
        if name == "Grep":
            pattern_target = json.dumps(inp).lower()
            return "reference" if "thorn.md" in pattern_target else "source_read"
        if name in ("Bash", "PowerShell"):
            command = inp.get("command", "")
            lowered = command.lower()
            if "thorn.md" in lowered and READS.search(command):
                return "reference"
            if BUILD_TEST.search(command):
                failed = is_error or bool(FAILURE.search(text))
                return "build_test_fail" if failed else "build_test_ok"
            if READS.search(command):
                return "source_read"
            return "tool_other"
        return "tool_other"

    # ----- main pass ------------------------------------------------------------------
    def run(self, path: Path) -> dict:
        records = [json.loads(line) for line in path.open(encoding="utf-8") if line.strip()]
        calls: list[Call] = []
        context: list[Piece] = []      # what is in the context now
        pending: list[Piece] = []      # arrived since the last call
        last_output: list[Piece] = []  # output pieces of the last call, re-sent with the next
        milestone = 1
        seen_requests = set()
        compactions = 0
        advisor_calls = 0
        anomalies = []
        prompt_seen = False
        first_time = None

        assistant_blocks: dict[str, list[dict]] = defaultdict(list)
        usage_of: dict[str, dict] = {}
        time_of: dict[str, str] = {}
        order: list[tuple[str, object]] = []
        for r in records:
            t = r.get("type")
            if t == "assistant":
                ref = r.get("requestRef") or r["message"].get("id")
                if ref not in usage_of:
                    usage_of[ref] = r["message"].get("usage") or {}
                    time_of[ref] = r.get("timestamp")
                    order.append(("call", ref))
                assistant_blocks[ref].extend(r["message"].get("content") or [])
            elif t == "user":
                order.append(("user", r))
            elif t == "attachment":
                order.append(("attachment", r))
            elif t == "system" and r.get("subtype") in ("compact_boundary",):
                order.append(("compact", r))

        for kind, item in order:
            if kind == "user":
                r = item
                content = r["message"].get("content")
                if isinstance(content, str) or (
                    isinstance(content, list) and content and all(b.get("type") == "text" for b in content)
                ):
                    text = text_of(content)
                    if r.get("isMeta") or text.startswith("<system-reminder>") or r.get("isCompactSummary"):
                        pending.append(Piece("harness", proxy(text)))
                        continue
                    if text.lstrip().startswith("<task-notification>"):
                        # a background command the agent started has ended: tool output
                        pending.append(Piece("tool_other", proxy(text)))
                        continue
                    if prompt_seen:
                        found = re.search(r"Milestone (\d+) of", text)
                        if found:
                            milestone = int(found.group(1))
                    prompt_seen = True
                    first_time = first_time or parse_time(r.get("timestamp"))
                    pending.append(Piece("brief", proxy(text)))
                    continue
                for block in content or []:
                    if block.get("type") == "tool_result":
                        category = self.classify_result(
                            block.get("tool_use_id"), block.get("content"), bool(block.get("is_error"))
                        )
                        text = text_of(block.get("content"))
                        tokens = proxy(text)
                        share = self.reference_share(text) if self.reference_lines else (
                            1.0 if category == "reference" else 0.0)
                        rest = "source_read" if category == "reference" else category
                        copied = round(tokens * share)
                        if copied:
                            pending.append(Piece("reference", copied))
                        if tokens - copied:
                            pending.append(Piece(rest, tokens - copied))
                    elif block.get("type") == "text":
                        pending.append(Piece("harness", proxy(block.get("text", ""))))
            elif kind == "attachment":
                rendered = item.get("rendered") or []
                text = "\n".join(x.get("content", "") for x in rendered if isinstance(x, dict))
                if text:
                    pending.append(Piece("harness", proxy(text)))
            elif kind == "compact":
                compactions += 1
            elif kind == "call":
                ref = item
                if ref in seen_requests:
                    continue
                seen_requests.add(ref)
                u = usage_of[ref]
                uncached = u.get("input_tokens", 0)
                cw = u.get("cache_creation_input_tokens", 0)
                cr = u.get("cache_read_input_tokens", 0)
                ctx = uncached + cw + cr
                out = u.get("output_tokens", 0)
                thinking = (u.get("output_tokens_details") or {}).get("thinking_tokens", 0)
                if (u.get("server_tool_use") or {}).get("advisor_requests"):
                    advisor_calls += u["server_tool_use"]["advisor_requests"]

                previous_ctx = calls[-1].context if calls else 0
                if not calls:
                    harness = self.harness_first
                    briefs = [p for p in pending if p.category == "brief"]
                    others = [p for p in pending if p.category != "brief"]
                    if harness is None:
                        harness = ctx - sum(p.proxy for p in briefs) * 1.25
                    rest = ctx - harness
                    brief_proxy = sum(p.proxy for p in briefs) or 1
                    for p in briefs:
                        p.tokens = rest * p.proxy / brief_proxy
                    for p in others:   # reminders sent with the first prompt are harness
                        p.tokens = 0.0
                    context = [Piece("harness", 0, harness)] + pending
                    if rest < 0:
                        anomalies.append(f"first call smaller than the harness estimate ({ctx} < {harness})")
                elif ctx < previous_ctx - 1000:
                    # a compaction or context edit: what remains is not known piece by piece
                    compactions += 1
                    anomalies.append(f"context shrank at call {len(calls) + 1}: {previous_ctx} -> {ctx}")
                    context = [Piece("compacted", 0, float(ctx))]
                    pending = []
                else:
                    reused = sum(p.tokens for p in last_output)
                    residual = ctx - previous_ctx - reused
                    new_proxy = sum(p.proxy for p in pending)
                    if pending and new_proxy > 0:
                        for p in pending:
                            p.tokens = residual * p.proxy / new_proxy
                    elif residual > 50:
                        pending = [Piece("harness", 0, residual)]
                    elif residual < -50:
                        anomalies.append(f"call {len(calls) + 1}: growth {ctx - previous_ctx} below the last output {reused:.0f}")
                    context.extend(last_output)
                    context.extend(pending)
                pending = []

                # this call's output, added to the context of the next call
                blocks = assistant_blocks[ref]
                outs: list[Piece] = []
                tools = []
                for b in blocks:
                    bt = b.get("type")
                    if bt == "thinking" or bt == "redacted_thinking":
                        continue
                    if bt == "text":
                        outs.append(Piece("text", proxy(b.get("text", ""))))
                    elif bt == "tool_use":
                        name = b.get("name", "?")
                        tools.append(name)
                        inp = b.get("input") or {}
                        self.tool_inputs[b.get("id")] = (name, inp)
                        outs.extend(self.classify_tool_use(name, inp))
                    elif bt == "server_tool_use":
                        tools.append(b.get("name", "server"))
                non_thinking = out - thinking
                total_proxy = sum(p.proxy for p in outs)
                for p in outs:
                    p.tokens = non_thinking * p.proxy / total_proxy if total_proxy else 0.0
                if total_proxy == 0 and non_thinking > 0:
                    outs.append(Piece("text", 0, float(non_thinking)))
                if thinking:
                    outs.insert(0, Piece("reasoning", 0, float(thinking)))
                last_output = outs

                composition = Counter()
                for p in context:
                    composition[p.category] += p.tokens
                output_by = Counter()
                for p in outs:
                    output_by[p.category] += p.tokens
                calls.append(Call(len(calls) + 1, milestone, parse_time(time_of[ref]), ctx,
                                  uncached, cw, cr, out, thinking, tools, dict(composition),
                                  dict(output_by)))

        return self.summarize(calls, last_output, compactions, advisor_calls, anomalies, first_time)

    # ----- report ---------------------------------------------------------------------
    @staticmethod
    def summarize(calls, _last_output, compactions, advisor_calls, anomalies, first_time) -> dict:
        milestones = {}
        for m in sorted({c.milestone for c in calls}):
            mc = [c for c in calls if c.milestone == m]
            cumulative = Counter()
            output_by = Counter()
            for c in mc:
                cumulative.update(c.composition)
                output_by.update(c.output_by)
            times = [c.time for c in mc if c.time]
            tool_counts = Counter(t for c in mc for t in c.tools)
            milestones[m] = {
                "calls": len(mc),
                "tool_calls": sum(tool_counts.values()),
                "tools": dict(tool_counts),
                "seconds": (max(times) - min(times)).total_seconds() if len(times) > 1 else 0.0,
                "input": sum(c.context for c in mc),
                "cache_read": sum(c.cache_read for c in mc),
                "cache_write": sum(c.cache_write for c in mc),
                "uncached": sum(c.uncached for c in mc),
                "output": sum(c.output for c in mc),
                "thinking": sum(c.thinking for c in mc),
                "context_end": mc[-1].context,
                "context_end_by": {k: round(v) for k, v in sorted(mc[-1].composition.items())},
                "input_by": {k: round(v) for k, v in sorted(cumulative.items())},
                "output_by": {k: round(v) for k, v in sorted(output_by.items())},
            }
        return {
            "calls": len(calls),
            "compactions": compactions,
            "advisor_calls": advisor_calls,
            "anomalies": anomalies,
            "start": first_time.isoformat() if first_time else None,
            "milestones": milestones,
            "per_call": [
                {"i": c.index, "m": c.milestone, "ctx": c.context, "out": c.output,
                 "think": c.thinking, "cr": c.cache_read, "cw": c.cache_write,
                 "tools": c.tools, "t": c.time.isoformat() if c.time else None,
                 "by": {k: round(v) for k, v in c.composition.items()}}
                for c in calls
            ],
        }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("transcript", type=Path)
    parser.add_argument("--project-dir", default="")
    parser.add_argument("--harness", type=int, default=None,
                        help="tokens of the fixed context before the brief (from a calibration probe)")
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    reference = args.reference.read_text(encoding="utf-8") if args.reference else None
    result = Analyzer(args.project_dir, args.harness, reference).run(args.transcript)
    for m, s in result["milestones"].items():
        print(f"milestone {m}: {s['calls']} calls, {s['tool_calls']} tool calls, {s['seconds']:.0f} s, "
              f"input {s['input']:,} (read {s['cache_read']:,}, write {s['cache_write']:,}), "
              f"output {s['output']:,} (thinking {s['thinking']:,}), context at end {s['context_end']:,}")
        print("   output by:", ", ".join(f"{k} {v:,}" for k, v in sorted(s["output_by"].items(), key=lambda kv: -kv[1])))
        print("   input by:", ", ".join(f"{k} {v:,}" for k, v in sorted(s["input_by"].items(), key=lambda kv: -kv[1])))
    if result["anomalies"]:
        print("anomalies:", *result["anomalies"][:10], sep="\n  ")
    if args.json:
        args.json.write_text(json.dumps(result, indent=1, default=str) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
