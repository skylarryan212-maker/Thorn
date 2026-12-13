"""Build the experimental self-hosted compiler on Linux/x86-64.

From the repository root: python3 bootstrap/build.py --out /tmp/new-directory
Pass --verify to run the language, diagnostics and project suites.
No Git checkout, global install or network access is performed.
"""

import argparse
import hashlib
import io
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib


ROOT = Path(__file__).resolve().parents[1]
HERE = ROOT / "bootstrap"
PIN = (HERE / "seed").read_text().strip()
# GitHub-generated source archive of the exact same commit. This optional
# offline path is useful for environments without a full Git checkout.
ARCHIVE_DIGEST = "faa176bc33b48e3b741d51aecccd357d5a6b13237f707deb392879ad205ce25a"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def call(*args, env, cwd=ROOT, timeout=240):
    p = subprocess.run(args, env=env, cwd=cwd, capture_output=True, timeout=timeout)
    if p.returncode:
        raise RuntimeError(f"{args}: exit {p.returncode}: {p.stderr[:1600]!r}")
    return p.stdout


def seed(work, archive):
    if not re.fullmatch("[0-9a-f]{40}", PIN):
        raise ValueError("expected a full Git commit in bootstrap/seed")
    print("Pinned Rust seed:", PIN, flush=True)
    if archive is None:
        data = subprocess.check_output(
            ["git", "archive", "--format=tar", PIN, "Cargo.toml", "Cargo.lock",
             "compiler", "bench/guardfuzz", "bench/scorecard"], cwd=ROOT)
        source = work / "seed"
    else:
        data = archive.read_bytes()
        if sha(data) != ARCHIVE_DIGEST:
            raise ValueError("seed archive does not match the pinned source")
        source = work / ("Thorn-" + PIN)
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:*") as files:
        files.extractall(source if archive is None else work, filter="data")
    if not (source / "compiler/src/main.rs").is_file():
        raise ValueError("invalid seed root")
    env = dict(os.environ, CARGO_TARGET_DIR=str(work / "seed-target"),
               THORN_CACHE=str(work / "seed-cache"), THORN_CC="gcc")
    subprocess.run(["cargo", "build", "--offline", "--locked"], cwd=source,
                   env=env, check=True, timeout=240)
    return work / "seed-target/debug/thorn"


def tool_environment(work):
    tools = work / "bin"
    tools.mkdir()
    for name in ("gcc", "as", "ld"):
        (tools / name).symlink_to(shutil.which(name))
    return {"PATH": str(tools), "TMPDIR": str(work), "LC_ALL": "C"}


def link(folder, data, env):
    folder.mkdir()
    for p in ["bootstrap/standalone_host.c", "bootstrap/values.h", "compiler/runtime/thorn_rt.h"]:
        shutil.copyfile(ROOT / p, folder / Path(p).name)
    shutil.copytree(ROOT / "compiler/std", folder / "std")
    for name in ["host.c", "thorn_copy.h", "thorn_abi.h", "task_abi.h", "tasks.c", "thorn.mjs"]:
        dst = "thorn.h" if name == "thorn_abi.h" else name
        shutil.copyfile(ROOT / "compiler/runtime" / name, folder / dst)
    # The experimental backend emits project host declarations by use.
    # Keep the matching desktop implementations with the stage artifact.
    with (folder / "host.c").open("ab") as host:
        for unit in ("stream.c", "sqlite.c"):
            host.write((ROOT / "compiler/runtime" / unit).read_bytes())
    (folder / "host_task.c").write_text(
        '#include "thorn.h"\n#include "task_abi.h"\n#include "host.c"\n#include "tasks.c"\n')
    version = tomllib.loads((ROOT / "compiler/Cargo.toml").read_text())["package"]["version"]
    (folder / "engine.c").write_bytes(data)
    call("gcc", '-DTHORN_VERSION="'+version+'"', "-std=gnu11", "-O1", "-ffp-contract=off",
         "-DTHORN_PLAIN_MALLOC=1", "standalone_host.c", "-lm", "-o", "thorn",
         cwd=folder, env=env)
    return folder / "thorn"


def bootstrap(work, archive):
    original = seed(work, archive)
    stage0 = work / "stage0"
    # The only invocation of the Rust compiler to compile a compiler.
    env0 = dict(os.environ, THORN_CC="gcc", THORN_CACHE=str(work / "seed-cache"))
    call(original, "build", "--v1", "bootstrap/engine.th", "-o", stage0, env=env0)
    env = tool_environment(work)
    before = None
    compiler = stage0
    for i in range(1, 4):
        args = [] if i == 1 else ["emit-c", "--v1"]
        data = call(compiler, *args, "bootstrap/engine.th", env=env)
        compiler = link(work / f"stage{i}", data, env)
        current = (data, compiler.read_bytes())
        print(f"stage {i} C: {sha(data)} CLI: {sha(current[1])}", flush=True)
        if before is not None and current != before:
            raise RuntimeError(f"stage {i} differs from its predecessor")
        before = current
    return original, work / "stage2/thorn", env


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="new directory for builds; otherwise temporary")
    parser.add_argument("--archive", type=Path, help="offline source tarball matching the pinned SHA256")
    parser.add_argument("--verify", action="store_true", help="run all stage-2 behavior suites")
    parser.add_argument("--web", action="store_true", help="include optional Zig and Node test")
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        parser.error("the standalone compiler is only supported on x86-64 Linux")
    if args.web and not args.verify:
        parser.error("--web requires --verify")
    if not args.out and not args.verify:
        parser.error("specify --out to keep the compiler or --verify to run ephemeral checks")
    os.chdir(ROOT)
    with tempfile.TemporaryDirectory(prefix="thorn-bootstrap-") as tmp:
        work = (args.out or Path(tmp) / "build").resolve()
        work.mkdir()
        original, stage, env = bootstrap(work, args.archive)
        if args.verify:
            import checks
            checks.verify(work, original, stage, env, args.web)
        if args.out:
            print("Keep this directory and its support files together:", stage.parent)


if __name__ == "__main__":
    main()
