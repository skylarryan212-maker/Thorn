"""Check the installed CLI's resident edit loop against a fresh full check."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[2]
MARK = "thorn-session "


class Session:
    def __init__(self, thorn, folder, *flags, env=None):
        self.child = subprocess.Popen(
            [thorn, "session", *flags], cwd=folder, env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            encoding="utf-8",
        )
        self.lines = queue.Queue()
        self.pump = threading.Thread(target=self._read, daemon=True)
        self.pump.start()

    def _read(self):
        for line in self.child.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        if self.child.poll() is None:
            try:
                self.child.stdin.write("quit\n")
                self.child.stdin.flush()
                self.child.wait(timeout=5)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                self.child.kill()
                self.child.wait()
        self.pump.join(timeout=1)
        self.child.stdin.close()
        self.child.stdout.close()

    def request(self, cmd, timeout=60):
        self.child.stdin.write(cmd + "\n")
        self.child.stdin.flush()
        output = []
        while True:
            line = self.lines.get(timeout=timeout)
            assert line is not None, (cmd, self.child.poll(), output)
            if not line.startswith(MARK):
                output.append(line)
                continue
            receipt = json.loads(line[len(MARK):])
            assert receipt["version"] == 1 and receipt["command"] == cmd, receipt
            return receipt, "".join(output)


def cli(thorn, folder, *args, env=None, ok=True):
    proc = subprocess.run(
        [thorn, *args], cwd=folder, env=env, encoding="utf-8", timeout=120,
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    assert (proc.returncode == 0) == ok, (args, proc.returncode, proc.stdout)
    return proc.stdout


def put(path, text):
    path.write_bytes(text.encode("utf-8"))


def verify_checks(thorn, work):
    app = work / "app"
    shutil.copytree(ROOT / "examples/strategy", app,
                    ignore=shutil.ignore_patterns("target", "__pycache__"))
    main, leaf = app / "src/main.th", app / "src/report.th"
    main0, leaf0 = main.read_bytes(), leaf.read_bytes()
    env = {**os.environ, "THORN_CC": "phase20-compile-not-expected"}
    with Session(thorn, app, env=env) as warm, Session(thorn, app, "--fresh", env=env) as fresh:
        def pair(ok=True, mention=None):
            w, actual = warm.request("check")
            f, clean = fresh.request("check")
            expected = cli(thorn, app, "check", env=env, ok=ok)
            assert actual == clean == expected, (actual, clean, expected)
            assert w["ok"] == f["ok"] == ok
            assert f["retainedBytes"] == 0 and f["lexHits"] == 0
            assert 0 < w["retainedBytes"] <= 2 * 1024 * 1024
            if mention:
                assert mention in actual, actual
            return w

        first = pair()
        assert first["lexMisses"] >= 4, first
        second = pair()
        assert second["lexHits"] > first["lexHits"] and second["lexMisses"] == first["lexMisses"]

        # Add UTF-8/CRLF bytes ahead of every imported file. Reused tokens
        # must still yield the new assembled program's exact locations.
        main.write_bytes("# Véga revision\r\n".encode() + main0)
        shifted = pair()
        assert shifted["lexHits"] > second["lexHits"]

        # The outer lexer can cache this interpolation; the parser must
        # still reject the nested expression at the right file and column.
        leaf.write_bytes(leaf0 + 'tail="é {1 2}"\n'.encode())
        one = pair(False, "src/report.th")
        main.write_bytes(b"# longer main file with another base\n" + main.read_bytes())
        two = pair(False, "src/report.th")
        assert two["lexHits"] > one["lexHits"]
        leaf.write_bytes(leaf0 + b"tail=~\n")
        pair(False, "src/report.th")
        leaf.write_bytes(leaf0)

        # Changing a declaration but not its callers must remain a type
        # error. Updating the caller and changing resolution exercise fresh
        # import and specialization work in both sessions.
        burn = app / "src/burn.th"
        burn0 = burn.read_bytes()
        assert b"reserve:int" in burn0
        burn.write_bytes(burn0.replace(b"reserve:int", b"reserve:str"))
        pair(False)
        burn.write_bytes(burn0)
        pair()
        dep = app / "vendor/trackscale/src/lib.th"
        dep.write_bytes(dep.read_bytes() + b"# leaf dependency changed\n")
        pair(False, "stale thorn.lock")
        cli(thorn, app, "lock", env=env)
        pair()

        put(app / "src/added.th", 'label()="opened"\n')
        main.write_bytes(b'use added\nprint(added.label())\n')
        pair()
        (app / "src/added.th").unlink()
        pair(False, "cannot find project module added")
        main.write_bytes(main0)
        pair()
    print("13 warm/fresh/ordinary check triples: exact diagnostics, offsets, locks, and edits")


def verify_builds(thorn, work):
    bridge = work / "bridge"
    shutil.copytree(ROOT / "examples/bridge", bridge, ignore=shutil.ignore_patterns("target"))
    suffix = ".exe" if os.name == "nt" else ""
    exe = bridge / "target" / ("bridge" + suffix)
    c = bridge / "native/bridge.c"
    edited = c.read_text(encoding="utf-8").replace('#include "thorn.h"', '#include "thorn.h"\n#include "label.h"')
    assert '"car: "' in edited
    put(c, edited.replace('"car: "', "LABEL"))
    label = c.with_name("label.h")
    put(label, '#define LABEL "car: "\n')
    with Session(thorn, bridge) as warm:
        first, _ = warm.request("build", timeout=120)
        assert first["ok"]
        assert cli(exe, bridge) == "car: Vega 71.425\n"

        # A native include changed but no Thorn bytes did. Lexing may hit
        # while the native compiler must recompile the bridge itself.
        put(label, '#define LABEL "lap: "\n')
        second, _ = warm.request("build", timeout=120)
        assert second["ok"] and second["lexHits"] > first["lexHits"]
        assert cli(exe, bridge) == "lap: Vega 71.425\n"
        cli(thorn, bridge, "build")
        assert cli(exe, bridge) == "lap: Vega 71.425\n"

        prev = hashlib.sha256(exe.read_bytes()).hexdigest()
        main = bridge / "src/main.th"
        root = main.read_bytes()
        put(main, "print(\n")
        bad, info = warm.request("build")
        assert not bad["ok"] and info == cli(thorn, bridge, "build", ok=False)
        assert hashlib.sha256(exe.read_bytes()).hexdigest() == prev
        main.write_bytes(root)
        put(label, '#define LABEL "car: "\n')
        result, info = warm.request("test", timeout=120)
        assert result["ok"] and "1 passed" in info
    print("Bridge compile/test parity; changed native header rebuilt and a failed edit published nothing")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--thorn", type=Path, required=True)
    ap.add_argument("--check-only", action="store_true")
    args = ap.parse_args()
    thorn = args.thorn.resolve()
    with tempfile.TemporaryDirectory(prefix="thorn-edit-loop-") as scratch:
        work = Path(scratch)
        verify_checks(thorn, work)
        if not args.check_only:
            verify_builds(thorn, work)


if __name__ == "__main__":
    main()
