"""Create clean OS-specific desktop and/or portable web ZIPs from this checkout."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"
BINARY = "lap_viewer.exe" if sys.platform == "win32" else "lap_viewer"


def web_notices(archive):
    # Include the bundled WASI libc notices from the same pinned Zig SDK.
    try:
        import ziglang
        sdk = Path(ziglang.__file__).resolve().parent / "lib"
    except ImportError:
        sdk = Path(json.loads(subprocess.check_output(["zig", "env"]))["lib_dir"])
    wasi = sdk / "libc/wasi"
    for path in ("LICENSE", "LICENSE-APACHE", "LICENSE-APACHE-LLVM", "LICENSE-MIT",
                 "libc-top-half/musl/COPYRIGHT", "libc-bottom-half/cloudlibc/LICENSE"):
        archive.write(wasi / path, "notices/wasi-libc/" + path)


def package(thorn, web):
    flags = ["--web"] if web else []
    subprocess.run([thorn, "build", *flags], cwd=ROOT, check=True)
    if web:
        files = [ROOT / "web" / name for name in ("index.html", "viewer.css", "viewer.mjs", "engine.mjs")]
        files += [TARGET / "thorn.mjs", TARGET / "lap_viewer.wasm"]
        name = "web"
        run = "Serve this directory over HTTP, e.g. python -m http.server 8000 --bind 127.0.0.1\nOpen http://127.0.0.1:8000/ in a WebAssembly browser."
    else:
        files = [ROOT / "viewer.pyw", TARGET / BINARY]
        name = "desktop-" + sys.platform
        run = "Install Python 3 with Tk. From this directory run python viewer.pyw.\nOn Unix use chmod +x lap_viewer after extracting if needed."
    files += [ROOT / "sample.csv", ROOT.parents[1] / "LICENSE"]
    dest = TARGET / (name + ".zip")
    with tempfile.TemporaryDirectory(dir=TARGET) as scratch:
        path = Path(scratch) / dest.name
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
            if web:
                web_notices(archive)
            for file in files:
                archive.write(file, file.name)
            archive.writestr("START.txt", "Pitwall / Lap viewer\n\n" + run + "\n"
                             "Open a UTF-8 CSV like sample.csv (car,lap,ms). Up to 1 MiB, "
                             "10,000 laps and 256 cars. No cloud uploads.\n")
        os.replace(path, dest)
    print(dest.name, dest.stat().st_size, "bytes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", default="thorn", help="Absolute path to the compiler or a name on PATH")
    parser.add_argument("target", nargs="?", default="both", choices=("both", "desktop", "web"))
    args = parser.parse_args()
    if args.target != "web":
        package(args.thorn, False)
    if args.target != "desktop":
        package(args.thorn, True)
