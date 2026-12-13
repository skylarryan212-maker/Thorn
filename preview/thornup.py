"""Local Thorn preview installer and pin-aware launcher. Python 3.12+, stdlib only."""

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile
import zipfile

PIN = "thorn-toolchain.json"
BIN = "thorn.exe" if os.name == "nt" else "thorn"
TEMPLATE = (
    "thorn.toml", "src/main.th", "src/timing.th", "fixtures/laps.csv",
    "tests/json.th", "tests/timing.th", "README.md",
)
FILES = (BIN, "LICENSE", *("laps/" + s for s in TEMPLATE))
TRIPLES = {
    ("Linux", "x86_64"): "x86_64-unknown-linux-gnu",
    ("Windows", "amd64"): "x86_64-pc-windows-msvc",
    ("Darwin", "arm64"): "aarch64-apple-darwin",
}


def target():
    machine = platform.system(), platform.machine().lower()
    if machine not in TRIPLES or sys.maxsize < 2**32:
        raise ValueError(f"unsupported preview host {machine}; see the support matrix")
    if machine[0] == "Linux" and platform.libc_ver()[0] != "glibc":
        raise ValueError("the Linux preview requires glibc; see the support matrix")
    return TRIPLES[machine]


def version(value):
    if not isinstance(value, str) or not re.fullmatch(
            r"0\.1\.0-preview\.[1-9][0-9]{0,7}", value):
        raise ValueError("use an exact preview version such as 0.1.0-preview.1")
    return value


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"expected a regular file: {path}")
    return path.read_bytes()


def home():
    path = Path(os.environ.get("THORN_HOME", Path.home() / ".thorn-previews"))
    if not path.is_absolute() or path.is_symlink() or path.is_junction():
        raise ValueError("THORN_HOME must be an absolute private directory, not a link")
    return path


def validate(meta, v, files):
    if (not isinstance(meta, dict) or type(meta.get("format")) is not int
            or meta["format"] != 1 or meta.get("version") != v):
        raise ValueError("invalid Thorn preview manifest or version")
    if meta.get("target") != target():
        raise ValueError(f"wrong preview target; expected {target()}")
    if not isinstance(meta.get("source"), str) or not re.fullmatch(r"[0-9a-f]{40}", meta["source"]):
        raise ValueError("missing or invalid source revision")
    if meta.get("files") != {name: sha(files[name]) for name in FILES}:
        raise ValueError("preview file checksum mismatch; do not run this installation")


def installed(v):
    path = home() / version(v)
    if path.is_symlink() or path.is_junction() or not path.is_dir():
        raise ValueError(f"{v} is not installed; install its verified archive first")
    meta = json.loads(read(path / "manifest.json"))
    validate(meta, v, {name: read(path / name) for name in FILES})
    return path


def install(archive, expected):
    # Authenticate the digest through a separate trusted channel. No downloaded
    # programs are run and the archive never controls any destination path.
    if not re.fullmatch(r"[0-9a-fA-F]{64}", expected):
        raise ValueError("provide the trusted archive SHA-256 (64 hex digits)")
    data = read(archive)
    if sha(data) != expected.lower():
        raise ValueError("archive SHA-256 mismatch; nothing installed")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        if sorted(z.namelist()) != sorted((*FILES, "manifest.json")):
            raise ValueError(f"unexpected archive contents; expected {target()} preview")
        if any(i.compress_type != zipfile.ZIP_STORED for i in z.infolist()):
            raise ValueError("expected an uncompressed preview archive")
        meta = json.loads(z.read("manifest.json"))
        v = version(meta.get("version") if isinstance(meta, dict) else None)
        files = {name: z.read(name) for name in FILES}
        validate(meta, v, files)
    parent = home()
    parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    dest = parent / v
    if dest.exists():
        if json.loads(read(installed(v) / "manifest.json")) != meta:
            raise ValueError(f"refusing to replace a different build of {v}")
        print(f"already installed {v}")
        return
    with tempfile.TemporaryDirectory(dir=parent) as temp:
        stage = Path(temp) / v
        for name, data in files.items():
            path = stage / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        (stage / BIN).chmod(0o700)
        (stage / "manifest.json").write_text(json.dumps(meta), encoding="utf-8")
        stage.rename(dest)
    print(f"installed {v} ({target()}, source {meta['source']}); no pins changed")


def project():
    here = Path.cwd()
    for path in (here, *here.parents):
        candidate = path / "thorn.toml"
        if candidate.is_file() or candidate.is_symlink():
            if candidate.is_symlink():
                raise ValueError("expected regular thorn.toml")
            return path
    raise ValueError("no thorn.toml here or above; use new DIR VERSION first")


def pins(root):
    if not (root / PIN).exists():
        raise ValueError("no workspace pin; use pin VERSION first")
    data = json.loads(read(root / PIN))
    if not isinstance(data, dict) or set(data) != {"current", "previous"}:
        raise ValueError(f"invalid {PIN}")
    prev = data["previous"]
    return version(data["current"]), None if prev is None else version(prev)


def pin(root, v, previous):
    installed(v)  # Reject unavailable or damaged versions before editing the pin.
    if (root / PIN).is_symlink():
        raise ValueError(f"expected regular {PIN}")
    text = json.dumps({"current": v, "previous": previous}) + "\n"
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        path = Path(tmp) / PIN
        path.write_text(text, encoding="utf-8", newline="\n")
        path.replace(root / PIN)
    print(f"pinned {v}")


def new_laps(dest, v):
    source = installed(v)
    if dest.exists() or dest.is_symlink():
        raise ValueError(f"destination already exists: {dest}")
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        stage = Path(temp) / "project"
        for name in TEMPLATE:
            path = stage / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(read(source / "laps" / name))
        (stage / ".gitignore").write_text("/target/\n", encoding="utf-8")
        pin(stage, v, None)
        stage.rename(dest)
    print(f"created Laps in {dest}")


def main():
    if sys.version_info < (3, 12):
        raise ValueError("thornup requires Python 3.12 or later")
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="op", required=True)
    add = commands.add_parser("install", help="install an independently verified local ZIP")
    add.add_argument("archive", type=Path)
    add.add_argument("sha256")
    create = commands.add_parser("new", help="create a pinned telemetry project")
    create.add_argument("directory", type=Path)
    create.add_argument("version")
    commands.add_parser("pin", help="set or upgrade the workspace pin").add_argument("version")
    commands.add_parser("rollback", help="switch to the previous verified workspace pin")
    commands.add_parser("exec", help="run the pinned compiler").add_argument(
        "args", nargs=argparse.REMAINDER)
    # The compiler owns all flags after exec, including --help and --version.
    forwarded = sys.argv[1:2] == ["exec"]
    args = parser.parse_args(["exec"] if forwarded else None)
    if args.op == "install":
        install(args.archive, args.sha256)
    elif args.op == "new":
        new_laps(args.directory, args.version)
    else:
        root = project()
        if args.op == "pin" and not (root / PIN).exists():
            pin(root, args.version, None)
            return 0
        current, previous = pins(root)
        if args.op == "exec":
            command = installed(current) / BIN
            return subprocess.run([command, *sys.argv[2:]]).returncode
        if args.op == "rollback" and previous is None:
            raise ValueError("no previous version in this workspace")
        v = previous if args.op == "rollback" else args.version
        if v != current:
            pin(root, v, current)
        else:
            installed(current)
            print(f"already pinned {current}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, zipfile.BadZipFile, RuntimeError) as error:
        sys.exit(f"thornup: {error}")
