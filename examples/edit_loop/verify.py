"""Check the installed CLI's resident edit loop against a fresh full check."""
import argparse
import hashlib
import http.client
import json
import os
from pathlib import Path
import queue
import shutil
import socket
import subprocess
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
MARK = "thorn-session "
DEV_OUTPUT = Path("target/dev-build")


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


def loopback(exe, folder, method, target, body=None):
    with socket.socket() as reserve:
        reserve.bind(("127.0.0.1", 0))
        port = reserve.getsockname()[1]
    with subprocess.Popen([exe, str(port), "1"], cwd=folder, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as child:
        try:
            for _ in range(120):
                con = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
                try:
                    con.request(method, target, body)
                    res = con.getresponse()
                    actual = (res.status, res.read().decode("utf-8"))
                    break
                except ConnectionRefusedError:
                    if child.poll() is not None:
                        raise RuntimeError(child.communicate())
                    time.sleep(0.025)
                finally:
                    con.close()
            else:
                raise RuntimeError("Service did not accept loopback connection")
            assert child.wait(timeout=5) == 0
            return actual
        finally:
            if child.poll() is None:
                child.kill()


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


def verify_profiles(thorn, work):
    suffix = ".exe" if os.name == "nt" else ""
    bridge = work / "profiles"
    shutil.copytree(ROOT / "examples/bridge", bridge, ignore=shutil.ignore_patterns("target"))
    release = bridge / "target" / ("bridge" + suffix)
    dev = bridge / DEV_OUTPUT / ("bridge" + suffix)
    cli(thorn, bridge, "build")
    prev = hashlib.sha256(release.read_bytes()).hexdigest()
    with Session(thorn, bridge, "--dev") as session:
        result, info = session.request("build", timeout=120)
        assert result["ok"], info
        assert cli(dev, bridge) == cli(release, bridge) == "car: Vega 71.425\n"
        result, info = session.request("test", timeout=120)
        assert result["ok"] and "1 passed" in info
        assert hashlib.sha256(release.read_bytes()).hexdigest() == prev
    cmd = os.environ.get("THORN_CC")
    if cmd:
        # The identical source and profile have to follow the new flags.
        adapter = bridge / "native/bridge.c"
        raw = adapter.read_text(encoding="utf-8")
        put(adapter, '#ifdef PHASE20_TEST_FLAG\n#define NEW_LABEL "lap: "\n'
            '#else\n#define NEW_LABEL "car: "\n#endif\n' + raw.replace('"car: "', "NEW_LABEL"))
        cli(thorn, bridge, "build", "--dev", env={**os.environ, "THORN_CC": cmd + " -DPHASE20_TEST_FLAG"})
        assert cli(dev, bridge) == "lap: Vega 71.425\n"
        cli(thorn, bridge, "build", "--dev")
        assert cli(dev, bridge) == "car: Vega 71.425\n"
        assert hashlib.sha256(release.read_bytes()).hexdigest() == prev
    assert "only supports native" in cli(thorn, bridge, "build", "--dev", "--web", ok=False)

    put(work / "unit.th", 'print("phase twenty")\n')
    put(work / "unit.dev.th", 'print("ordinary dotted name")\n')
    cli(thorn, work, "build", "unit.th")
    cli(thorn, work, "build", "unit.dev.th")
    normal = work / ("unit" + suffix)
    dotted = work / ("unit.dev" + suffix)
    before = [hashlib.sha256(path.read_bytes()).hexdigest() for path in (normal, dotted)]
    assert "require -o OUT" in cli(thorn, work, "build", "--dev", "unit.th", ok=False)
    separate = "unit-development" + suffix
    cli(thorn, work, "build", "--dev", "unit.th", "-o", separate)
    assert cli(work / separate, work) == cli(normal, work) == "phase twenty\n"
    assert cli(dotted, work) == "ordinary dotted name\n"
    assert [hashlib.sha256(path.read_bytes()).hexdigest() for path in (normal, dotted)] == before
    assert cli(thorn, work, "run", "--dev", "unit.th") == "phase twenty\n"

    lib = work / "telemetry"
    shutil.copytree(ROOT / "examples/telemetry", lib, ignore=shutil.ignore_patterns("target"))
    cli(thorn, lib, "build", "--dev")
    assert (lib / DEV_OUTPUT / "telemetry_v1.h").is_file()
    dev_archive = lib / DEV_OUTPUT / "telemetry_v1.a"
    dev_archive_hash = hashlib.sha256(dev_archive.read_bytes()).hexdigest()
    assert not (lib / "target/telemetry_v1.a").exists()
    assert "target/telemetry_v1.a" in cli(thorn, lib, "build")
    assert (lib / "target/telemetry_v1.a").stat().st_size > 0
    assert hashlib.sha256(dev_archive.read_bytes()).hexdigest() == dev_archive_hash
    print("Standalone, bridge and native-library dev artifacts stay separate; flags recompile")


def verify_dev_package_name(thorn, work):
    suffix = ".exe" if os.name == "nt" else ""
    for sequence in (("release", "dev"), ("dev", "release")):
        folder = work / (sequence[0] + "-first")
        folder.mkdir()
        app = folder / "dev"
        cli(thorn, folder, "new", "dev")
        checks = {}
        for mode in sequence:
            cli(thorn, app, "build", *(["--dev"] if mode == "dev" else []))
            out = app / (DEV_OUTPUT if mode == "dev" else Path("target"))
            checks[out / ("dev" + suffix)] = None
            for path, previous in checks.items():
                assert cli(path, app) == "Hello, world!\n"
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                assert previous is None or previous == digest
                checks[path] = digest
    print("Package named dev: release-first and dev-first both keep separate runnable binaries")


def verify_service(thorn, work):
    service = work / "edit_service"
    (service / "src").mkdir(parents=True)
    (service / "tests").mkdir()
    shutil.copytree(ROOT / "examples/strategy/vendor", service / "vendor")
    put(service / "thorn.toml", """[package]
name = "edit_service"
version = "0.1.0"
edition = "v1"

[dependencies]
pitfuel = "vendor/pitfuel"
""")
    put(service / "src/main.th", """use std.http
use app
port=int(args[0]??"0")?
print(http.listen(port)?)
http.serve_one(app.route)?
http.stop()
""")
    app = service / "src/app.th"
    put(app, """use std.http
use pkg.pitfuel as fuel
route(r:http.Request):http.Response=
 if r.method=="GET"&&r.target=="/reserve":
  reserve=fuel.reserve(7)
  return http.Response(200,"text/plain","reserve={reserve}")
 http.Response(404,"text/plain","not found")
""")
    cli(thorn, service, "lock")
    exe = service / "target" / ("edit_service.exe" if os.name == "nt" else "edit_service")
    with Session(thorn, service) as warm, Session(thorn, service, "--fresh") as fresh:
        def check(number):
            for session in (warm, fresh):
                build, output = session.request("build", timeout=120)
                assert build["ok"], output
                assert loopback(exe, service, "GET", "/reserve") == (200, f"reserve={number}")

        check(7)
        leaf = service / "vendor/trackscale/src/lib.th"
        put(leaf, "nonnegative(n:int):int=max(n+2,0)\n")
        assert not warm.request("check")[0]["ok"]
        cli(thorn, service, "lock")
        check(9)
        api = service / "vendor/pitfuel/src/lib.th"
        old = api.read_text(encoding="utf-8")
        assert "reserve(r:int)" in old
        put(api, old.replace("reserve(r:int):int=units.nonnegative(r)",
                             "reserve(r:int,bonus:int):int=units.nonnegative(r+bonus)"))
        cli(thorn, service, "lock")
        before = hashlib.sha256(exe.read_bytes()).hexdigest()
        rejected = [session.request("build") for session in (warm, fresh)]
        assert all(not r["ok"] for r, _ in rejected) and rejected[0][1] == rejected[1][1]
        assert hashlib.sha256(exe.read_bytes()).hexdigest() == before
        put(app, app.read_text(encoding="utf-8").replace("fuel.reserve(7)", "fuel.reserve(7,3)"))
        check(12)
        put(service / "tests/service.th", """use app
use std.http
r=app.route(http.Request("GET","/reserve",{},""))
if r.status!=200||r.body!="reserve=12":panic("wrong reserve")
""")
        result, info = warm.request("test", timeout=120)
        assert result["ok"], info
    print("Two pinned packages: leaf 7 -> 9, invalid public API rejected, repaired service 12")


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
            verify_profiles(thorn, work)
            verify_dev_package_name(thorn, work)
            verify_service(thorn, work)


if __name__ == "__main__":
    main()
