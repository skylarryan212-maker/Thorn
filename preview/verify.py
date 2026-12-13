"""Run the real installer and CLI in a clean temporary workspace, without publishing."""

import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import zipfile

from package import ROOT, git, package
from thornup import BIN, PIN, sha, target

OLD, NEW = ("0.1.0-preview.1", "0.1.0-preview.2")


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def exercise(scratch, old, new):
    home = scratch / "toolchains"
    app = scratch / "race day"
    manager = scratch / "thornup.py"
    shutil.copyfile(ROOT / "preview/thornup.py", manager)
    env = dict(os.environ, THORN_HOME=str(home), THORN_CACHE=str(scratch / "cache"))
    for key in ("THORN_PREVIEW_VERSION", "THORN_WHOLE", "PYTHONPATH"):
        env.pop(key, None)
    (scratch / "cache").mkdir(mode=0o700)

    def call(*argv, cwd=scratch, stdin="", missing=False, ok=True):
        variables = env if not missing else dict(env, THORN_CC="thorn-no-such-native-tool")
        result = subprocess.run([sys.executable, "-I", manager, *argv], env=variables,
                                cwd=cwd, input=stdin, capture_output=True, text=True,
                                encoding="utf-8", errors="replace", timeout=180)
        require((result.returncode == 0) == ok,
                f"{argv}: status {result.returncode}\n{result.stdout}\n{result.stderr}")
        return result.stdout if ok else result.stderr

    def compiler(*args, **kw):
        return call("exec", *args, cwd=app, **kw)

    def identity(expected):
        observed = call("exec", "--version", cwd=app / "src").strip()
        require(observed == "thorn " + expected, observed)

    for archive in (old, new):
        with zipfile.ZipFile(archive) as z:
            meta = json.loads(z.read("manifest.json"))
            require(meta["source"] == git("rev-parse", "HEAD").decode().strip(),
                    "preview archive built from a different commit")
    # A trusted download may still be the wrong platform or mispackaged.
    # Use the actual compiler bytes and correct outer hashes in both controls.
    with zipfile.ZipFile(old) as original:
        contents = {name: original.read(name) for name in original.namelist()}
    for fault, reason in (("target", "wrong preview target"), ("files", "checksum mismatch")):
        bad = scratch / (fault + ".zip")
        manifest = json.loads(contents["manifest.json"])
        if fault == "target":
            manifest["target"] = "unsupported-host"
        else:
            manifest["files"][BIN] = "0" * 64
        with zipfile.ZipFile(bad, "x") as z:
            for name, data in contents.items():
                z.writestr(name, json.dumps(manifest) if name == "manifest.json" else data)
        require(reason in call("install", bad, sha(bad.read_bytes()), ok=False), reason)
        require(not home.exists(), "incorrect package changed the installation")
    old_hash, new_hash = (sha(p.read_bytes()) for p in (old, new))
    require("SHA-256 mismatch" in call("install", old, new_hash, ok=False), "accepted wrong digest")
    require(not home.exists(), "failed install modified the new home")
    call("install", old, old_hash)
    require("already installed" in call("install", old, old_hash), "non-idempotent install")
    call("new", app, OLD)
    call("new", app, OLD, ok=False)
    identity(OLD)
    print("PASS verified install, digest refusal, fresh starter, nested workspace resolution")
    require("THORN_CC" in compiler("doctor", missing=True, ok=False), "missing doctor advice")
    compiler("check", missing=True)
    print(compiler("doctor").strip())
    compiler("build")
    exe = app / "target" / ("laps.exe" if os.name == "nt" else "laps")
    before = sha(exe.read_bytes())
    require("2 passed" in compiler("test"), "Laps tests not run")
    sample = "fixtures/laps.csv"
    expected = {"file": "laps.csv", "results": [
        {"car": "Vega", "laps": 3, "best_ms": 71425, "mean_ms": 72248},
        {"car": "Comet", "laps": 3, "best_ms": 72190, "mean_ms": 72553}]}
    release = compiler("run", "--", sample)
    require(json.loads(release) == expected, release)
    require(subprocess.check_output([exe, sample], cwd=app, text=True, timeout=15) == release,
            "published executable output differs")
    # Stderr carries the debugger; program stdout must remain exactly usable.
    p = subprocess.run([sys.executable, "-I", manager, "exec", "debug", "--break",
                        "src/timing.th:5", "--", sample], cwd=app, env=env,
                       input="where\nstep\ncontinue\n", text=True, encoding="utf-8",
                       capture_output=True, timeout=180)
    require(p.returncode == 0 and p.stdout == release, p.stderr)
    require("race day" not in p.stderr, "project directory leaked into debugger trace")
    for fragment in ("breakpoint at ", "#0 timing__row", "#1 timing_standings",
                     "#2 timing_report", "#3 main", "step at ", "/src/timing.th:6"):
        require(fragment in p.stderr, p.stderr)
    require(sha(exe.read_bytes()) == before, "debugging overwrote the release binary")
    require("no executable breakpoint" in compiler("debug", "--break", "src/main.th:1",
                                                    ok=False), "accepted an import")
    print("PASS missing-tool diagnosis, check/build/test/run, source breakpoint, four frames, step, continue")
    timing = app / "src/timing.th"
    edited = timing.read_bytes() + b"\n# my local edits\n"
    timing.write_bytes(edited)
    pin = app / PIN
    initial = pin.read_bytes()
    call("pin", NEW, cwd=app, ok=False)
    require(pin.read_bytes() == initial, "failed upgrade changed pin")
    call("install", new, new_hash)
    identity(OLD)
    call("pin", NEW, cwd=app)
    identity(NEW)
    require("2 passed" in compiler("test"), "Laps tests failed after upgrade")
    require(compiler("run", "--", sample) == release, "different result after upgrade")
    second = scratch / "other"
    call("new", second, NEW)
    call("rollback", cwd=app)
    identity(OLD)
    require(compiler("run", "--", sample) == release, "different result after rollback")
    require(call("exec", "version", cwd=second).strip() == "thorn " + NEW,
            "pin in a different workspace changed")
    require(timing.read_bytes() == edited, "upgrade replaced local source")
    require("2 passed" in compiler("test"), "Laps tests failed after rollback")
    (home / NEW / BIN).write_bytes(b"broken copy in disposable install")
    require("checksum mismatch" in call("exec", "version", cwd=second, ok=False),
            "corrupt local binary accepted")
    before = pin.read_bytes()
    call("rollback", cwd=app, ok=False)
    require(pin.read_bytes() == before, "failed rollback changed pin")
    identity(OLD)
    print("PASS independent pins, real binary switch, rollback, corruption refusal; no public release")


def main():
    if len(sys.argv) != 1:
        sys.exit("usage: python preview/verify.py")
    print(f"native {platform.platform()}, Python {platform.python_version()}, {target()}", flush=True)
    print("source", git("rev-parse", "HEAD").decode().strip(), flush=True)
    with tempfile.TemporaryDirectory(prefix="thorn-preview-") as tmp:
        out = Path(tmp)
        # Trust only archives created here from the checked-out commit. The
        # public installer instead requires an independently trusted digest.
        exercise(out, package(OLD, out), package(NEW, out))


if __name__ == "__main__":
    main()
