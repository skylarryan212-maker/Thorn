"""Build a local Thorn release candidate from an exact committed tree. Does not publish."""

import argparse
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

from thornup import BIN, FILES, TEMPLATE, sha, target, version

ROOT = Path(__file__).resolve().parents[1]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def package(v, out):
    triple = target()
    revision = git("rev-parse", "--verify", "HEAD").decode().strip()
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"thorn-{v}-{triple}.zip"
    with tempfile.TemporaryDirectory() as temp:
        source = Path(temp)
        # Only tracked files from this commit, never the developer's target
        # directory, generated fixtures or uncommitted application sources.
        with zipfile.ZipFile(io.BytesIO(git(
                "archive", "--format=zip", revision, "Cargo.toml", "Cargo.lock",
                "compiler", "bench/scorecard", "bench/guardfuzz", "LICENSE", "examples/laps",
        ))) as z:
            z.extractall(source)
        env = dict(os.environ, THORN_PREVIEW_VERSION=v)
        subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "-p", "thorn",
                        "--target", triple, "--target-dir", source / "target"],
                       cwd=source, env=env, check=True)
        binary = source / "target" / triple / "release" / BIN
        identity = subprocess.check_output([binary, "version"], cwd=source, text=True)
        if identity.strip() != "thorn " + v:
            raise ValueError("unexpected preview compiler identity")
        files = {BIN: binary.read_bytes(), "LICENSE": (source / "LICENSE").read_bytes()}
        for name in TEMPLATE:
            files["laps/" + name] = (source / "examples/laps" / name).read_bytes()
        manifest = {
            "format": 1, "target": triple, "source": revision, "version": v,
            "files": {name: sha(files[name]) for name in FILES},
        }
        files["manifest.json"] = json.dumps(manifest, sort_keys=True).encode()
        with zipfile.ZipFile(archive, "x") as z:
            for name, data in files.items():
                z.writestr(zipfile.ZipInfo(name), data)
    print(f"{sha(archive.read_bytes())}  {archive.name}")
    return archive


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", type=version)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    package(args.version, args.out)
