"""Run bookkeeping for the Phase 6 long-session study.

  python trial.py prepare RUN PROJECT LANGUAGE MODEL [--ref full|quick]
      copy the starter to the trial directory and record the run
  python trial.py brief RUN K
      print the message that starts milestone K (milestone 1 includes the session rules)
  python trial.py snapshot RUN K
      copy the trial directory as it is now and grade it with the hidden suite for milestone K
  python trial.py audit RUN TRANSCRIPT
      list tool calls that touched anything outside the trial directory or used the advisor
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TRIALS = Path(os.environ.get("TEMP") or tempfile.gettempdir()) / "p6"
RUNS = HERE / "runs"
SKIP = {"target", "__pycache__", ".ruff_cache", ".pytest_cache", ".mypy_cache"}

LANGUAGE_LINE = {
    "python": "It is written in Python 3 and uses only the standard library.",
    "rust": "It is written in Rust and uses only the standard library.",
    "thorn": "It is written in Thorn, a new programming language; THORN.md in the project is its reference.",
}

RULES = """You are working on a project in {dir}. {language}

How to work:
- Work only in {dir}: do not read, search or change anything outside it. Give file tools absolute
  paths inside it, and start every shell command with `cd {dir} && `.
- Do not use the advisor tool.
- README.md describes the program, its code, and how to build, run and test it.
- The work comes in milestones, one at a time. Finish each one completely, as in a real project:
  code, tests and README, with all tests passing.
- When a milestone is finished, reply with the single line DONE. If you cannot finish it, reply
  with one line, STUCK: and the reason. If a milestone has taken about 60 tool calls and is still
  not finished, stop and reply STUCK.

"""

REMINDER = "\n\nWhen it is finished, reply DONE (or STUCK: and the reason)."


def meta_path(run: str) -> Path:
    return RUNS / run / "meta.json"


def load_meta(run: str) -> dict:
    return json.loads(meta_path(run).read_text(encoding="utf-8"))


def copy_tree(src: Path, dst: Path) -> None:
    shutil.copytree(src, dst, ignore=lambda d, names: [n for n in names if n in SKIP])


def prepare(run: str, project: str, language: str, model: str, ref: str) -> None:
    trial = TRIALS / run
    if trial.exists() or meta_path(run).exists():
        raise SystemExit(f"{run} already exists")
    copy_tree(HERE / project / "starter" / language, trial)
    if language == "thorn":
        shutil.copy(HERE / "refdocs" / f"THORN.{ref}.md", trial / "THORN.md")
    meta = {"run": run, "project": project, "language": language, "model": model,
            "reference": ref if language == "thorn" else None, "dir": trial.as_posix()}
    meta_path(run).parent.mkdir(parents=True)
    meta_path(run).write_text(json.dumps(meta, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(meta))


def brief(run: str, k: int) -> str:
    meta = load_meta(run)
    text = (HERE / meta["project"] / "milestones" / f"m{k}.md").read_text(encoding="utf-8").strip()
    if k == 1:
        return RULES.format(dir=meta["dir"], language=LANGUAGE_LINE[meta["language"]]) + text
    return text + REMINDER


def snapshot(run: str, k: int) -> dict:
    sys.path.insert(0, str(HERE))
    from grade import grade

    meta = load_meta(run)
    dst = RUNS / run / f"m{k}"
    if dst.exists():
        shutil.rmtree(dst)
    copy_tree(Path(meta["dir"]), dst)
    result = grade(meta["language"], dst, HERE / meta["project"] / "hidden" / f"m{k}.json")
    (RUNS / run / f"grade-m{k}.json").write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    # the build output is not part of the snapshot
    for name in SKIP:
        for p in dst.rglob(name):
            if p.is_dir():
                shutil.rmtree(p, ignore_errors=True)
    return result


def norm(path: str) -> str:
    p = path.replace("\\", "/").strip().strip("'\"").lower()
    m = re.match(r"^/([a-z])/(.*)", p)
    if m:
        p = f"{m.group(1)}:/{m.group(2)}"
    return p.rstrip("/")


ABS = re.compile(r"(?<![\w.])(?:[A-Za-z]:[\\/]|/[a-z]/)[^\s\"'`;|&<>)]*")


def audit(run: str, transcript: Path) -> list[str]:
    meta = load_meta(run)
    root = norm(meta["dir"])
    allowed_prefixes = (root,)
    problems = []
    for line in transcript.open(encoding="utf-8"):
        r = json.loads(line)
        if r.get("type") != "assistant":
            continue
        for b in r["message"].get("content") or []:
            if b.get("type") == "server_tool_use" or (b.get("type") == "tool_use" and b.get("name") == "advisor"):
                problems.append(f"advisor or server tool: {b.get('name')}")
                continue
            if b.get("type") != "tool_use":
                continue
            name, inp = b.get("name"), b.get("input") or {}
            paths = []
            if name in ("Read", "Write", "Edit", "MultiEdit", "NotebookEdit"):
                paths.append(inp.get("file_path", ""))
            elif name in ("Glob", "Grep"):
                if not inp.get("path"):
                    problems.append(f"{name} without a path: {json.dumps(inp)[:160]}")
                else:
                    paths.append(inp["path"])
            elif name in ("Bash", "PowerShell"):
                command = inp.get("command", "")
                start = norm(command[:len(meta["dir"]) + 8])
                if not (start.startswith(f"cd {root}") or start.startswith(f'cd "{root}')
                        or start.startswith(f"cd '{root}") or start.startswith(f"set-location {root}")):
                    problems.append(f"{name} not starting in the trial directory: {command[:160]}")
                paths.extend(ABS.findall(command))
                if re.search(r"(^|[\s/\\])\.\.([/\\\s]|$)", command):
                    problems.append(f"{name} uses '..': {command[:160]}")
            for p in paths:
                n = norm(p)
                if not any(n == a or n.startswith(a + "/") for a in allowed_prefixes):
                    problems.append(f"{name} outside the trial directory: {p[:160]}")
    return problems


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("prepare")
    p.add_argument("run")
    p.add_argument("project")
    p.add_argument("language", choices=sorted(LANGUAGE_LINE))
    p.add_argument("model")
    p.add_argument("--ref", choices=["full", "quick"], default="full")
    b = sub.add_parser("brief")
    b.add_argument("run")
    b.add_argument("k", type=int)
    s = sub.add_parser("snapshot")
    s.add_argument("run")
    s.add_argument("k", type=int)
    a = sub.add_parser("audit")
    a.add_argument("run")
    a.add_argument("transcript", type=Path)
    args = parser.parse_args()
    if args.cmd == "prepare":
        prepare(args.run, args.project, args.language, args.model, args.ref)
    elif args.cmd == "brief":
        sys.stdout.reconfigure(encoding="utf-8")
        print(brief(args.run, args.k))
    elif args.cmd == "snapshot":
        r = snapshot(args.run, args.k)
        print(f"{args.run} m{args.k}: {r['passed']}/{r['cases']}{'' if r['built'] else ' BUILD FAILED'}")
        for case_id, reason in r["failures"].items():
            print(f"  FAIL {case_id}: {reason.splitlines()[0]}")
    else:
        problems = audit(args.run, args.transcript)
        print(f"{args.run}: {len(problems)} problems")
        for line in problems:
            print("  " + line)


if __name__ == "__main__":
    main()
