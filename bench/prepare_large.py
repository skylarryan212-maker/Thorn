"""Restore pinned Phase 1 fixtures and generate the three additional scorecard inputs."""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import random
import subprocess
import sys
import urllib.request
import zipfile
from pathlib import Path

from gen_inputs import GENERATORS, TASKS

ROOT = TASKS.parent.parent
MANIFEST = ROOT / "bench" / "large-fixtures.json"
URL = ("https://github.com/skylarryan212-maker/Thorn/releases/download/"
       "phase-1-fixtures-v1/thorn-phase1-large-outputs.zip")


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def fixture_path(root: Path, name: str) -> Path:
    """Use ordinary files below the selected checkout, not linked fixture trees."""
    path = root / name
    if not path.parent.is_dir():
        raise ValueError(f"expected a fixture directory: {path.parent}")
    if path.parent.resolve(strict=True) != path.parent or path.is_symlink():
        raise ValueError(f"refusing linked fixture path: {path}")
    if path.exists() and not path.is_file():
        raise ValueError(f"expected a regular fixture file: {path}")
    return path


def prepare(archive: bytes | None = None, *, from_worktree: Path | None = None) -> int:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    if manifest["schema"] != 1:
        raise ValueError("unsupported large fixture manifest")
    tasks = sorted(p for p in TASKS.iterdir() if p.is_dir())
    paths = {p.name: f"bench/tasks/{p.name}/tests/3" for p in tasks}
    outputs = {p + ".out" for p in paths.values()}
    inputs = {p + ".in" for p in paths.values()}
    if set(manifest["files"]) != inputs | outputs:
        raise ValueError("large fixture manifest does not match the task list")
    if from_worktree is not None:
        if archive is not None:
            raise ValueError("choose either an archive or a worktree")
        source = from_worktree.resolve(strict=True)
        if source.samefile(ROOT):
            raise ValueError("choose a different source worktree")
        # Use only the destination's task list, pinned hashes and input generators.
        files = {p: fixture_path(source, p).read_bytes() for p in sorted(outputs)}
    else:
        if archive is None or sha256(archive) != manifest["archive_sha256"]:
            raise ValueError("large output archive does not match the pinned checksum")
        with zipfile.ZipFile(io.BytesIO(archive)) as z:
            if sorted(z.namelist()) != sorted(outputs):
                raise ValueError("unexpected archive contents")
            files = {p: z.read(p) for p in outputs}
    for task, path in paths.items():
        files[path + ".in"] = GENERATORS["g" + task[:2]](
            random.Random(f"{task}/large"), "large"
        ).encode("utf-8")
    # Validate the entire set before writing anything.
    for path, data in files.items():
        if sha256(data) != manifest["files"][path]:
            raise ValueError(f"{path} does not match the pinned checksum")
    missing = []
    for path, data in sorted(files.items()):
        dest = fixture_path(ROOT, path) if from_worktree is not None else ROOT / path
        if not dest.exists():
            missing.append((dest, data))
        elif dest.read_bytes() != data:
            raise ValueError(f"refusing to overwrite a different local fixture: {path}")
    for dest, data in missing:
        with dest.open("xb") as output:
            output.write(data)
    return len(files)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    source = p.add_mutually_exclusive_group()
    source.add_argument("--archive", type=Path, help="use an already downloaded output archive")
    source.add_argument("--from-worktree", type=Path, metavar="PATH",
                        help="reuse large outputs from a prepared Thorn checkout, offline")
    args = p.parse_args()
    try:
        raw = None
        if args.archive:
            raw = args.archive.read_bytes()
        elif args.from_worktree is None:
            with urllib.request.urlopen(URL, timeout=60) as result:
                raw = result.read(4 * 1024 * 1024 + 1)
            if len(raw) > 4 * 1024 * 1024:
                raise ValueError("large output archive exceeds expected size")
        count = prepare(raw, from_worktree=args.from_worktree)
        print(f"Verified {count} large benchmark files.", flush=True)
        subprocess.run(
            [sys.executable, "-B", ROOT / "bench/tasks-extended/fixtures.py", "--prepare"],
            cwd=ROOT, check=True,
        )
    except (OSError, ValueError, zipfile.BadZipFile, subprocess.CalledProcessError) as exc:
        p.exit(1, f"Cannot prepare large fixtures: {exc}\n")


if __name__ == "__main__":
    main()
