"""Drive one Phase 6 run: four milestones in one headless Claude Code session.

Each milestone is one `claude -p` call in the run's directory; milestones after the first resume the
same session, so the agent keeps its whole context. After each milestone the directory is copied and
graded with the hidden suite (trial.py snapshot). The agent sees neither.

Usage: python drive.py RUN [--first K] [--last K]
The run must have been prepared with trial.py prepare. Results go to runs/RUN/.
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import trial  # noqa: E402

MODELS = {"sonnet": "claude-sonnet-5-5", "haiku": "claude-haiku-5-5"}
TOOLS = "Read,Write,Edit,Bash,Glob,Grep"
MAX_TURNS = 120          # the protocol's hard stop per milestone
TIMEOUT = 75 * 60        # seconds per milestone, a guard against a hung process


def claude_binary() -> str:
    path = os.environ.get("P6_CLAUDE")
    if not path or not Path(path).is_file():
        raise SystemExit("set P6_CLAUDE to the Claude Code executable")
    return path


def clean_environment() -> dict:
    """The caller's environment without Claude Code session or API settings."""
    return {k: v for k, v in os.environ.items()
            if not k.upper().startswith(("CLAUDE", "ANTHROPIC", "P6_"))}


def command(meta: dict, prompt: str, session: str | None) -> list[str]:
    cmd = [claude_binary(), "-p", prompt,
           "--model", MODELS[meta["model"]], "--effort", "high",
           "--tools", TOOLS, "--strict-mcp-config", "--disable-slash-commands",
           "--setting-sources", "project,local", "--settings", '{"autoMemoryEnabled":false}',
           "--permission-mode", "bypassPermissions",
           "--max-turns", str(MAX_TURNS), "--output-format", "json"]
    if session:
        cmd += ["--resume", session]
    return cmd


def log(run: str, text: str) -> None:
    line = f"{time.strftime('%H:%M:%S')} {text}"
    print(line, flush=True)
    with (trial.RUNS / run / "log.txt").open("a", encoding="utf-8") as f:
        f.write(line + "\n")


def milestone(run: str, k: int) -> None:
    meta = trial.load_meta(run)
    prompt = trial.brief(run, k)
    session = meta.get("sessions", [None])[-1] if k > 1 else None
    started = time.time()
    log(run, f"m{k} start (resume {session})")
    try:
        done = subprocess.run(command(meta, prompt, session), cwd=meta["dir"], env=clean_environment(),
                              stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", errors="replace",
                              timeout=TIMEOUT)
        stdout, stderr, code = done.stdout, done.stderr, done.returncode
    except subprocess.TimeoutExpired as e:
        stdout = e.stdout if isinstance(e.stdout, str) else (e.stdout or b"").decode("utf-8", "replace")
        stderr, code = "timed out", -1
    seconds = round(time.time() - started, 1)
    try:
        result = json.loads(stdout.strip().splitlines()[-1]) if stdout.strip() else {}
    except (json.JSONDecodeError, IndexError):
        result = {"unparsed_stdout": stdout[-4000:]}
    result["_exit"], result["_seconds"], result["_stderr"] = code, seconds, stderr[-4000:]
    (trial.RUNS / run / f"m{k}.result.json").write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    meta = trial.load_meta(run)
    if result.get("session_id"):
        meta.setdefault("sessions", []).append(result["session_id"])
    meta.setdefault("milestones", {})[str(k)] = {
        "seconds": seconds, "exit": code, "subtype": result.get("subtype"),
        "is_error": result.get("is_error"), "turns": result.get("num_turns"),
        "reply": (result.get("result") or "")[-300:], "session": result.get("session_id"),
    }
    trial.meta_path(run).write_text(json.dumps(meta, indent=1) + "\n", encoding="utf-8")
    log(run, f"m{k} done in {seconds} s, exit {code}, {result.get('subtype')}, turns {result.get('num_turns')}, "
             f"reply: {(result.get('result') or '').strip()[-120:]!r}")
    graded = trial.snapshot(run, k)
    log(run, f"m{k} graded {graded['passed']}/{graded['cases']}{'' if graded['built'] else ' (build failed)'}")
    if result.get("is_error") and not result.get("session_id"):
        raise SystemExit(f"{run} m{k}: the session failed to start: {result.get('result')}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("run")
    parser.add_argument("--first", type=int, default=1)
    parser.add_argument("--last", type=int)
    args = parser.parse_args()
    project = trial.load_meta(args.run)["project"]
    last = args.last or len(list((HERE / project / "milestones").glob("m*.md")))
    for k in range(args.first, last + 1):
        milestone(args.run, k)


if __name__ == "__main__":
    main()
