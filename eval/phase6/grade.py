"""Grade a project snapshot against a hidden acceptance suite.

The snapshot is built the way its README says (`thorn build`, `cargo build --release`, or
nothing for Python), then every case runs the program in a fresh directory that holds only the
case's input files. A case passes when the exit status matches and, after normalizing line
endings and trailing whitespace, stdout matches; an error case must also print nothing on stdout
and its message on stderr.

Usage: python grade.py LANGUAGE SNAPSHOT_DIR SUITE.json [--json OUT.json]
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

CASE_TIMEOUT = 20
BUILD_TIMEOUT = 900


def normalize(text: str) -> str:
    lines = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    return "\n".join(line.rstrip() for line in lines).strip("\n")


def find_exe(root: Path, name: str) -> Path | None:
    preferred = root / (name + (".exe" if os.name == "nt" else ""))
    if preferred.is_file():
        return preferred
    found = [p for p in root.glob("*.exe" if os.name == "nt" else "*") if p.is_file()]
    return found[0] if len(found) == 1 else None


def build(language: str, snapshot: Path, work: Path, program: str) -> tuple[list[str] | None, dict, str]:
    """Return (program argv, environment, build log). The snapshot is copied first, so a build never
    writes into it."""
    env = dict(os.environ)
    snapshot = Path(shutil.copytree(snapshot, work / "project",
                                    ignore=shutil.ignore_patterns("target", "__pycache__")))
    if language == "python":
        env["PYTHONPATH"] = str(snapshot)
        return [sys.executable, "-m", program], env, ""
    if language == "thorn":
        cmd = ["thorn", "build"]
        cwd = snapshot
    elif language == "rust":
        env["CARGO_TARGET_DIR"] = str(work / "cargo-target")
        cmd = ["cargo", "build", "--release", "--quiet"]
        cwd = snapshot
    else:
        raise SystemExit(f"unknown language {language}")
    try:
        done = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True,
                              encoding="utf-8", errors="replace", timeout=BUILD_TIMEOUT)
    except subprocess.TimeoutExpired:
        return None, env, "build timed out"
    log = done.stdout + done.stderr
    if done.returncode != 0:
        return None, env, log
    if language == "thorn":
        exe = find_exe(snapshot / "target", program)
    else:
        exe = find_exe(work / "cargo-target" / "release", program)
    if exe is None:
        return None, env, log + "\nno executable found"
    return [str(exe)], env, log


def run_case(program: list[str], env: dict, case: dict) -> str | None:
    """Return None when the case passes, else the reason it failed."""
    with tempfile.TemporaryDirectory() as tmp:
        for name, text in case["files"].items():
            Path(tmp, name).write_text(text, encoding="utf-8", newline="\n")
        try:
            done = subprocess.run([*program, *case["args"]], cwd=tmp, env=env,
                                  capture_output=True, timeout=CASE_TIMEOUT)
        except subprocess.TimeoutExpired:
            return "timed out"
    stdout = done.stdout.decode("utf-8", errors="replace")
    stderr = done.stderr.decode("utf-8", errors="replace")
    if done.returncode != case["exit"]:
        return f"exit {done.returncode}, expected {case['exit']}; stderr: {stderr.strip()[:200]}"
    if case["stderr_contains"] is not None:
        if normalize(stdout):
            return f"printed to stdout on error: {normalize(stdout)[:200]}"
        if case["stderr_contains"] not in normalize(stderr):
            return f"stderr lacks the message; stderr: {stderr.strip()[:300]}"
        return None
    if normalize(stdout) != normalize(case["stdout"]):
        return f"stdout differs:\n{normalize(stdout)[:600]}\n--- expected:\n{normalize(case['stdout'])[:600]}"
    return None


def grade(language: str, snapshot: Path, suite_path: Path, program: str = "laps") -> dict:
    suite = json.loads(suite_path.read_text(encoding="utf-8"))
    work = Path(tempfile.mkdtemp(prefix="p6-grade-"))
    try:
        start = time.monotonic()
        argv, env, log = build(language, snapshot, work, program)
        build_seconds = round(time.monotonic() - start, 1)
        failures = {}
        if argv is None:
            failures = {case["id"]: "build failed" for case in suite}
        else:
            for case in suite:
                reason = run_case(argv, env, case)
                if reason is not None:
                    failures[case["id"]] = reason
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return {
        "suite": suite_path.name,
        "language": language,
        "built": argv is not None,
        "build_seconds": build_seconds,
        "build_log": log[-2000:] if argv is None else "",
        "cases": len(suite),
        "passed": len(suite) - len(failures),
        "failures": failures,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("language", choices=["thorn", "rust", "python"])
    parser.add_argument("snapshot", type=Path)
    parser.add_argument("suite", type=Path)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--program", default="laps", help="the executable and Python module name")
    args = parser.parse_args()
    result = grade(args.language, args.snapshot.resolve(), args.suite.resolve(), args.program)
    print(f"{result['suite']} {result['language']}: {result['passed']}/{result['cases']} "
          f"(build {result['build_seconds']} s{'' if result['built'] else ', FAILED'})")
    for case_id, reason in result["failures"].items():
        print(f"  FAIL {case_id}: {reason.splitlines()[0]}")
    if not result["built"]:
        print(result["build_log"])
    if args.json:
        args.json.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
