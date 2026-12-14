# Pitwall / lap viewer

Open a lap session on a desktop or in a browser. Select a car to see its lap times and seconds off its own best. The sample has **20 laps, 4 cars**; Vega leads at **1:11.425**. Comet is 0.512 s behind. No service, signup or upload required.

## Build from a fresh checkout

Install Rust 1.92 (Cargo), a native C compiler (GCC 14 on Linux or Zig on Windows), Python 3 with Tk, and Zig 0.14.1 for WebAssembly. On Linux, install your distribution's Tkinter package if `python -m tkinter` does not open a window. On Windows enable Tcl/Tk in the Python installer. Use a fresh Python virtual environment, activated for all commands below, and keep Cargo's bin directory on PATH. The commands use `python`, which may be `python3` outside a virtual environment.

From the repository root:

```sh
python -m pip install ziglang==0.14.1
cargo install --locked --path compiler
cd examples/lap_viewer
thorn deps
thorn check
thorn test
python tools/package.py
```

If Windows needs an explicit native toolchain, set `$env:THORN_CC = "python -m ziglang cc"` in PowerShell before `thorn test`. Use `python tools/package.py desktop` or `python tools/package.py web` for just one target. The desktop-only build does not need Zig when a native compiler is available. The script does not install dependencies. It calls `thorn build` and/or `thorn build --web`, then ZIPs a fixed file list, not the contents of a potentially stale output directory.

The complete source dependency, `pace@1.0.0`, is already vendored. `thorn deps` checks its SHA-256 against `thorn.lock`. Do **not** run `thorn lock` to make a mismatch disappear. The [package guide](../../docs/projects.md#sharing-source-packages) explains how to restore this exact version. No package download occurs on a normal build; after installing the tools these commands work offline.

## Check ZIP repeatability

For the same target and byte-identical files, including the compiled engine and any SDK notices, the packager produces the same ZIP bytes with the same Python and zlib builds. It writes entries in a fixed order using DEFLATE, dates them 1980-01-01 00:00:00, and records Unix permissions 0755 for the desktop engine and 0644 for everything else. Some extractors ignore these permissions. Different compiler outputs, line endings or compression tools can still change the ZIP. This is not a guarantee of reproducible binaries or identical archives across platforms.

Run `python tools/package_test.py` from this directory for the offline check (tested with CPython 3.12.16 and zlib 1.3.2 on Linux). It uses stand-in build products and notices, varies paths, timestamps and permissions, then changes a payload byte and checks that a failed pack preserves the prior ZIP. It does not replace the [host checks](#verify-both-hosts).

## Run or share the ZIPs

- **Windows:** Extract `target/desktop-win32.zip` into an empty directory. Run `python viewer.pyw` there or double-click the script with Python's windowed launcher. Keep `lap_viewer.exe` and `sample.csv` beside it. Python with Tk is required on the receiving computer; Thorn, Rust and Zig aren't.
- **Linux:** Extract `target/desktop-linux.zip`, run `chmod +x lap_viewer` if needed, then `python viewer.pyw` under a graphical session. Build a separate native archive per OS/architecture. For either desktop, `python viewer.pyw` also works in this source directory after `thorn build`.
- **Browser:** Extract `target/web.zip` into an empty directory. Serve that directory (not the repository) with `python -m http.server 8000 --bind 127.0.0.1`. Visit <http://127.0.0.1:8000/> in a modern browser with module workers and WebAssembly enabled. Opening `index.html` directly as `file:` will not work. For static hosting, serve `.mjs` as JavaScript and include the worker, WebAssembly, CSS, sample and notices unchanged. No Python or Thorn installation is needed by browser visitors.

If you have both archives, the web one works on a computer with no native build. The desktop ZIP is not a signed installer and does not bundle Python. See the [target contract and measurements](../../docs/decisions/phase-8.md).

## Bring your own data

Choose **Open CSV**, or **Load sample** to restore the example. Start with this exact header:

```csv
car,lap,ms
Vega,1,73200
Comet,1,73010
Vega,2,71425
```

- UTF-8 with optional BOM and LF or CRLF. Use plain, unquoted comma-separated fields. The name is 1–32 characters, no comma, quote, ASCII controls or surrounding whitespace.
- Positive integral lap numbers (up to 10 digits) must increase for each car. Times are integral milliseconds from 1 through 86,400,000. No blank rows. At most 1 MiB, 10,000 laps and 256 cars.
- Cars rank by fastest lap, then name. Mean time truncates to milliseconds. Gap is to the session best; “To best” is to that car's best. Ties show BEST. Invalid data shows a message and keeps the last valid session visible.

## Verify both hosts

After packaging:

```sh
python tools/desktop_test.py --measure
node tools/compare.mjs
python -m pip install playwright==1.62.0
python -m playwright install chromium
python tools/browser_test.py
```

The desktop check exercises real Tk controls. Append an extracted desktop directory to use the distributed binary; Windows uses a hidden window to avoid stealing focus. The Node check compares native output against the actual browser module in 81 cases. The Chromium test starts a temporary loopback server for the extracted browser ZIP; `THORN_CHROMIUM` optionally selects an installed headless executable. To test restoring the vendored source via HTTPS on Linux, run `python tools/fetch_test.py` with curl and OpenSSL installed. It works in a temporary copy, trusts a temporary test certificate only in the child process, then stops its server and rebuilds both targets.
