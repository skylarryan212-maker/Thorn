"""Build a relocatable Relay application in a new directory. No shared install state."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

APP = Path(__file__).resolve().parents[1]
BINARY = "relay.exe" if sys.platform == "win32" else "relay"


def browser(project, output, tsc):
    import ziglang
    if subprocess.check_output(["python", "-m", "ziglang", "version"], text=True).strip() != "0.14.1":
        raise RuntimeError("activate a Python environment with ziglang==0.14.1")
    if subprocess.check_output(["node", tsc, "--version"], text=True).strip() != "Version 5.9.3":
        raise RuntimeError("supply the TypeScript 5.9.3 bin/tsc entry point")
    subprocess.run(["node", tsc, "--project", APP / "web", "--outDir", output],
                   check=True, timeout=90)
    for name in ("relay.wasm", "thorn.mjs"):
        shutil.copyfile(project / "target" / name, output / name)
    for name in ("index.html", "relay.css", "serve.py"):
        shutil.copyfile(APP / "web" / name, output / name)
    wasi = Path(ziglang.__file__).resolve().parent / "lib/libc/wasi"
    for name in ("LICENSE", "LICENSE-APACHE", "LICENSE-APACHE-LLVM", "LICENSE-MIT",
                 "libc-top-half/musl/COPYRIGHT", "libc-bottom-half/cloudlibc/LICENSE"):
        notice = output / "notices/wasi-libc" / name
        notice.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(wasi / name, notice)


def install(thorn, target, destination, level=2, tsc=None):
    if destination.exists() or destination.is_symlink():
        raise FileExistsError("choose a new install directory: " + str(destination))
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="relay-build-", dir=destination.parent) as tmp:
        project = Path(tmp)
        output = project / "package"
        output.mkdir(mode=0o700)
        shutil.copyfile(APP / "thorn.toml", project / "thorn.toml")
        for directory in ("src", "tests"):
            shutil.copytree(APP / directory, project / directory)
        if level == 1:
            (project / "src/version.th").write_text("level()=1\n", encoding="utf-8")
        for cmd in (["check"], ["test"], ["build", "--web"] if target == "web" else ["build"]):
            subprocess.run([thorn, *cmd], cwd=project, check=True, timeout=180)
        if target == "web":
            browser(project, output, tsc)
        else:
            shutil.copyfile(project / "target" / BINARY, output / BINARY)
            (output / BINARY).chmod(0o700)
            shutil.copyfile(APP / "dashboard.pyw", output / "dashboard.pyw")
        shutil.copyfile(APP / "stint.csv", output / "stint.csv")
        shutil.copyfile(APP.parents[1] / "LICENSE", output / "LICENSE")
        (output / "PREVIEW").write_text(f"{target} {level}\n", encoding="ascii")
        manifest = "".join(
            f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.relative_to(output).as_posix()}\n"
            for path in sorted(output.rglob("*")) if path.is_file()
        )
        (output / "SHA256SUMS").write_text(manifest, encoding="utf-8", newline="\n")
        output.rename(destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=("desktop", "web"))
    parser.add_argument("--thorn", type=Path, required=True, help="path to the Thorn executable")
    parser.add_argument("--out", type=Path, required=True, help="new installation directory")
    parser.add_argument("--tsc", type=Path, help="path to typescript/bin/tsc (web only)")
    parser.add_argument("--level", type=int, choices=(1, 2), default=2,
                        help="1 builds the earlier save format for the upgrade rehearsal")
    args = parser.parse_args()
    if args.target == "web" and not args.tsc:
        parser.error("--tsc is required for web")
    install(args.thorn.resolve(), args.target, args.out.absolute(), args.level, args.tsc)
    print("Installed Relay", args.target, args.level, "in", args.out)
