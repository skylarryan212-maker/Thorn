"""Verify the three expansion tasks, including all large inputs; never time programs."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import fixtures

ROOT = fixtures.ROOT
THORN = ROOT.parents[1] / "target" / "release" / ("thorn.exe" if os.name == "nt" else "thorn")


def controls(name):
    if name == "39-message-index":
        yield "0 1\nlost lost\n"
        yield "4 3\nI|é é é\nE|é　🚗\nW|é\t🚗\n|\né é\n🚗 🚗\né É\n"
        yield "6 1\n\nII|tag\nE|two|pipes\nW|\nI| \t　\nI|foo foo\nfoo foo\n"
    elif name == "40-cycle-audit":
        yield "1 0\n"
        yield "4 5\n0 0\n1 2\n2 3\n3 1\n3 1\n"
        yield "513 512\n" + "".join(f"{v} {v+1}\n" for v in range(512))
    else:
        yield ""
        yield "-1 1\n0 0\n" * 512
        yield "0 0\n" * 1023 + "32767 -32768\n" + "0 0\n" * 17


def verify(name, work):
    task = ROOT / name
    tests = task / "tests"
    commands = {"Python": [sys.executable, "-B", task / "sol.py"]}
    for lang, cmd in (
        ("Rust", ["rustc", "--edition", "2021", "-C", "opt-level=3", task / "sol.rs"]),
        ("C++", [os.getenv("CXX", "g++"), "-O2", "-std=c++17", task / "sol.cpp"]),
        ("Thorn", [THORN, "build", task / "sol.th"]),
        ("Thorn-v1", [THORN, "build", "--v1", task / "sol.th"]),
    ):
        binary = work / (lang + (".exe" if os.name == "nt" else ""))
        subprocess.run([*cmd, "-o", binary], check=True)
        commands[lang] = [binary]

    def compare(label, data, expected=None):
        for lang, cmd in commands.items():
            actual = subprocess.run(cmd, input=data, stdout=subprocess.PIPE, check=True,
                                    timeout=60).stdout.replace(b"\r\n", b"\n")
            if expected is None:
                expected = actual  # Python oracle for additional controls only.
            elif actual != expected:
                raise SystemExit(f"{name} {label}: {lang} output mismatch")
        print(f"{name} {label}: {', '.join(commands)} agree")

    for i in (1, 2, 3):
        compare(i, (tests / f"{i}.in").read_bytes(), (tests / f"{i}.out").read_bytes())
    for i, data in enumerate(controls(name), 1):
        compare(f"control {i}", data.encode())


if __name__ == "__main__":
    fixtures.check()
    with tempfile.TemporaryDirectory() as directory:
        for task in fixtures.TASKS:
            verify(task, Path(directory))
