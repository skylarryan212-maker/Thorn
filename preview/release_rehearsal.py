"""Privately rehearse two preview upgrades; no publishing, signing or external service."""
import argparse
from contextlib import closing
import io
import json
import os
from pathlib import Path
import platform
import re
import shutil
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import zipfile

from package import ROOT, git, package
from thornup import BIN, PIN, sha, target

# These are hand-selected, already merged compiler revisions, not public RCs.
SERIES = (
    ("0.1.0-preview.2400", "d17fa9cf337f5c0e1158770566e74cb3d0efcda7"),
    ("0.1.0-preview.2401", "2c4799b95e61d29c1015cfc75e696c3a6b9f6b16"),
    ("0.1.0-preview.2402", "683108de5f33979c7d8c3fdccef4e3fb98529e14"),
)
STRATEGY = "Vega: 7300 mL\nAster: 470 mL\nNorth: 350 mL\n"
TOOLCHAINS = {
    "x86_64-unknown-linux-gnu": "gcc",
    "x86_64-pc-windows-msvc": "python -m ziglang cc",
    "aarch64-apple-darwin": "clang",
}


def need(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(argv, cwd, env, *, error=None):
    result = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True,
                            encoding="utf-8", timeout=180)
    expected = result.returncode == 0 if error is None else (
        result.returncode != 0 and error in result.stderr + result.stdout)
    need(expected, f"{argv}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def c_version(root, env):
    # Match the compiler's whitespace-split THORN_CC contract. Shell
    # parsing would treat backslashes in a Windows executable path as escapes.
    output = run([*env["THORN_CC"].split(), "--version"], root, env).splitlines()
    need(output, "the configured C toolchain did not report a version")
    return output[0]


def artifact(archive, candidate):
    v, revision = candidate
    with zipfile.ZipFile(archive) as z:
        manifest = json.loads(z.read("manifest.json"))
        binary = sha(z.read(BIN))
    need((manifest["version"], manifest["source"], manifest["target"], manifest["files"][BIN])
         == (v, revision, target(), binary), "archive identity differs from the planned candidate")
    return {"version": v, "source": revision, "target": target(),
            "compiler_tree": git("rev-parse", revision + ":compiler").decode().strip(),
            "archive_sha256": sha(archive.read_bytes()), "binary_sha256": binary}


def stage(root, name):
    # Keep the starter projects at the original source even while advancing
    # the compiler. No copy of a developer's data, target/ or dirty checkout.
    path = "examples/" + name
    with zipfile.ZipFile(io.BytesIO(git("archive", "--format=zip", SERIES[0][1], path))) as z:
        z.extractall(root)
    return root / path


def compiler_checks(cli, project):
    for action in ("check", "build", "test"):
        result = cli(project, "exec", action)
        if action == "test":
            need(re.search(r"(?m)^[1-9][0-9]* passed$", result), "no project tests executed")


def check_strategy(cli, work, env, original):
    need((work / "thorn.lock").read_bytes() == original, "compiler altered dependency lock")
    cli(work, "exec", "deps")
    compiler_checks(cli, work)
    name = "strategy.exe" if os.name == "nt" else "strategy"
    need(run([work / "target" / name], work, env) == STRATEGY, "unexpected Strategy output")


def switch_dependency(cli, work, env, lock):
    """Keep exact manifest, lock and original dependency available for restore."""
    pattern = 'pitfuel = "vendor/pitfuel"'
    manifest = work / "thorn.toml"
    locked = work / "thorn.lock"
    original = manifest.read_bytes()
    pin = (work / PIN).read_bytes()
    expected = pattern.encode()
    need(original.count(expected) == 1, "unexpected original dependency declaration")
    second = work / "vendor/pitfuel-next"
    shutil.copytree(work / "vendor/pitfuel", second)
    spec = second / "thorn.toml"
    spec.write_bytes(spec.read_bytes().replace(b'"1.1.0"', b'"1.1.1"'))
    src = second / "src/lib.th"
    src.write_bytes(src.read_bytes() + b"\n# Compatible patch release for the local rehearsal.\n")
    manifest.write_bytes(original.replace(expected, b'pitfuel = "vendor/pitfuel-next"'))
    cli(work, "exec", "check", error="lock")
    need(locked.read_bytes() == lock, "check rewrote the previous lock")
    cli(work, "exec", "lock")
    updated = locked.read_bytes()
    need(b"pitfuel 1.1.1 vendor/pitfuel-next" in updated and updated != lock,
         "the new dependency was not selected")
    check_strategy(cli, work, env, updated)

    # Restore rather than relock: exercise exact old bytes offline.
    manifest.write_bytes(original)
    locked.write_bytes(lock)
    check_strategy(cli, work, env, lock)
    need((work / PIN).read_bytes() == pin, "dependency rollback changed the compiler pin")
    return {"old_lock_sha256": sha(lock), "updated_lock_sha256": sha(updated),
            "rejected_before_relock": True, "restored_offline": True}


def paddock(root, cli):
    """Run only the supported local Unix-socket lane, without the TLS proxy."""
    sys.path.insert(0, str(ROOT / "examples/paddock/tools"))
    from support import init, request, service
    work = stage(root / "projects", "paddock")
    state, backup = root / "p", root / "backup"
    binary = work / "target/paddock"
    expected = [(1, 1, 74000), (1, 2, 71500), (2, 1, 70000)]

    def rows(db, wanted):
        with closing(sqlite3.connect(f"{db.as_uri()}?mode=ro", uri=True)) as conn:
            need(conn.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
                 and conn.execute("PRAGMA user_version").fetchone() == (1,)
                 and conn.execute("SELECT team,lap,ms FROM laps ORDER BY team,lap").fetchall()
                 == wanted, "unexpected Paddock database")

    for index, (v, _) in enumerate(SERIES):
        cli(work, "pin", v)
        need(cli(work, "exec", "version").strip() == "thorn " + v, "wrong Paddock compiler")
        compiler_checks(cli, work)
        if index == 0:
            init(binary, state)
        else:
            rows(state / "paddock.db", expected[:index])
        with service(binary, state):
            need(request(state, "ops", "/health") == (200, {"api": 2})
                 and request(state, "ops", "/ready") == (200, {"ready": True}),
                 "Paddock is not ready after a compiler switch")
            if index:
                previous = expected[index - 1]
                need(request(state, "red", "/v1/best") ==
                     (200, {"lap": previous[1], "ms": previous[2]}), "pre-upgrade laps missing")
            actor = "blue" if index == 2 else "red"
            if index == 2:
                need(request(state, actor, "/v1/best") == (200, {}), "new writer not isolated")
            _, lap, ms = expected[index]
            need(request(state, actor, "/v1/laps", f"{lap},{ms}\n".encode()) ==
                 (200, {"stored": 1}), "normal write did not commit")
            need(request(state, actor, "/v1/laps", b"4,60000\ninvalid\n")[0] == 400,
                 "bad sample batch was not refused")
        rows(state / "paddock.db", expected[:index + 1])
        if index == 0:
            backup.mkdir(mode=0o700)
            # Drain before snapshotting; SQLite's backup includes committed WAL.
            with closing(sqlite3.connect(state / "paddock.db")) as original, closing(
                    sqlite3.connect(backup / "paddock.db")) as copy:
                original.backup(copy)

    cli(work, "rollback")
    need(cli(work, "exec", "version").strip() == "thorn " + SERIES[1][0],
         "Paddock rollback did not reselect the first candidate")
    compiler_checks(cli, work)
    with service(binary, state):
        need(request(state, "red", "/v1/best") == (200, {"lap": 2, "ms": 71500})
             and request(state, "blue", "/v1/best") == (200, {"lap": 1, "ms": 70000}),
             "compiler rollback lost new writes")
    rows(state / "paddock.db", expected)
    cli(work, "pin", SERIES[0][0])
    compiler_checks(cli, work)
    with service(binary, backup):
        need(request(backup, "red", "/v1/best") == (200, {"lap": 1, "ms": 74000})
             and request(backup, "blue", "/v1/best") == (200, {}), "separate backup not restored")
    rows(backup / "paddock.db", expected[:1])
    rows(state / "paddock.db", expected)
    return {"lane": "Linux private Unix socket; no proxy or operator trial", "compiler_upgrades": 2,
            "retained_rows": len(expected), "restored_backup_rows": 1, "rejected_batches": 3}


def exercise(root):
    triple = target()
    for index, (_, rev) in enumerate(SERIES):
        require_ancestor = SERIES[index + 1][1] if index + 1 < len(SERIES) else "HEAD"
        git("merge-base", "--is-ancestor", rev, require_ancestor)
    env = dict(os.environ, THORN_HOME=str(root / "toolchains"),
               THORN_CACHE=str(root / "cache"), PYTHONUTF8="1")
    env["THORN_CC"] = env.get("THORN_CC") or TOOLCHAINS[triple]
    for key in ("THORN_PREVIEW_VERSION", "THORN_WHOLE"):
        env.pop(key, None)
    (root / "cache").mkdir(mode=0o700)
    launcher = root / "thornup.py"
    shutil.copyfile(ROOT / "preview/thornup.py", launcher)
    cc = c_version(root, env)

    def cli(cwd, *args, error=None):
        return run([sys.executable, "-I", launcher, *args], cwd, env, error=error)

    print(f"Private release rehearsal: {triple}", flush=True)
    archives = [package(v, root / "archives", source_revision=rev, reproducible=True)
                for v, rev in SERIES]
    repeat = package(SERIES[-1][0], root / "repeat", source_revision=SERIES[-1][1], reproducible=True)
    files = [artifact(path, candidate) for path, candidate in zip(archives, SERIES, strict=True)]
    need(repeat.read_bytes() == archives[-1].read_bytes(), "separate RC2 builds differ byte-for-byte")
    for field in ("compiler_tree", "binary_sha256"):
        need(len({item[field] for item in files}) == len(files), f"candidate {field} values are not distinct")
    print("Separate RC2 builds produced identical bytes", flush=True)

    # Authenticity comes from the trusted checkout here. In an outside trial
    # the maintainer must authenticate each digest independently of the ZIP.
    cli(root, "install", archives[0], files[1]["archive_sha256"], error="SHA-256 mismatch")
    need(not (root / "toolchains").exists(), "digest mismatch changed the install")
    cli(root, "install", archives[0], files[0]["archive_sha256"])
    work = stage(root / "projects", "strategy")
    main = work / "src/main.th"
    saved = main.read_bytes() + b"\n# Local edit preserved through upgrades.\n"
    main.write_bytes(saved)
    lock = (work / "thorn.lock").read_bytes()
    cli(work, "pin", SERIES[0][0])
    for i, record in enumerate(files):
        v = record["version"]
        if i:
            pin = (work / PIN).read_bytes()
            cli(work, "pin", v, error="not installed")
            need((work / PIN).read_bytes() == pin, "unavailable candidate changed the workspace")
            cli(root, "install", archives[i], record["archive_sha256"])
            need((work / PIN).read_bytes() == pin, "install of separate candidate changed the workspace")
            cli(work, "pin", v)
        need(cli(work, "exec", "version").strip() == "thorn " + v, "wrong Strategy compiler")
        check_strategy(cli, work, env, lock)
    dependency = switch_dependency(cli, work, env, lock)
    cli(work, "rollback")
    need(cli(work, "exec", "version").strip() == "thorn " + SERIES[1][0], "wrong rollback compiler")
    check_strategy(cli, work, env, lock)
    need(main.read_bytes() == saved, "upgrade replaced the worktree edit")
    print("Strategy: two upgrades, refused digest and pin, exact lock restore and executable rollback", flush=True)
    service_result = paddock(root, cli) if platform.system() == "Linux" else {
        "lane": "not run: Paddock private service is Linux-only"}
    receipt = {
        "kind": "private-automated-rehearsal-not-release",
        "host": platform.platform(), "target": triple, "python": platform.python_version(),
        "rust": run(["rustc", "+1.92.0", "-V"], root, env).strip(),
        "cc": cc,
        "repeated_rc2_archive_bytes_equal": True, "candidates": files,
        "strategy": {"compiler_upgrades": 2, "compiler_rollback": True,
                     "stale_pin_unchanged": True, "local_edit_unchanged": True,
                     "output": STRATEGY.splitlines(), "dependency": dependency},
        "paddock": service_result,
    }
    (root / "receipt.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(receipt, sort_keys=True), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="retain artifacts in a new private directory outside the checkout")
    args = parser.parse_args()
    if args.out:
        root = args.out.resolve()
        need(not root.is_relative_to(ROOT), "choose a new private directory outside the checkout")
        root.mkdir(mode=0o700)
        exercise(root)
    else:
        with TemporaryDirectory(prefix="thorn-rc-") as tmp:
            exercise(Path(tmp))


if __name__ == "__main__":
    main()
