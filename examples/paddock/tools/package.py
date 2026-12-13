"""Build two local release candidates, not a distribution or publisher."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import tempfile

APP = Path(__file__).resolve().parents[1]


def build(thorn, dest):
    dest.mkdir(mode=0o700)
    for api in (1, 2):
        with tempfile.TemporaryDirectory(prefix="paddock-build-") as root:
            p = Path(root)
            shutil.copyfile(APP / "thorn.toml", p / "thorn.toml")
            for name in ("src", "tests"):
                shutil.copytree(APP / name, p / name)
            if api == 1:
                (p / "src/version.th").write_text("level()=1\n")
            for cmd in ("check", "test", "build"):
                subprocess.run([thorn, cmd], cwd=p, check=True, timeout=180)
            binary = dest / f"paddock-v{api}"
            shutil.copyfile(p / "target/paddock", binary)
            binary.chmod(0o700)
    for name in ("deploy.py", "proxy.conf.in"):
        shutil.copyfile(APP / "tools" / name, dest / name)
    shutil.copyfile(APP / "README.md", dest / "README.md")
    manifest = "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                       for p in sorted(dest.iterdir()))
    (dest / "SHA256SUMS").write_text(manifest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path, help="new directory")
    args = parser.parse_args()
    build(args.thorn.resolve(), args.out.resolve())
