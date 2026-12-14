# Relay · a lap dashboard for a race engineer

Open a recording, set a target lap time and a rolling average, then compare laps against that target. The [Thorn command](src/board.th) owns validation, the recording, settings, upgrades and all timing calculations. [Tk](dashboard.pyw) runs the native command offline. The [web app](web/relay.ts) runs the same command as WebAssembly in a dedicated worker and can follow the latest lap from a local [Paddock v2 preview](../paddock). [What was verified and the limits](../../docs/decisions/phase-18.md).

## Install a desktop preview

Use a clean checkout and a new destination per build. On Windows x64 use Rust 1.92.0, Python 3.13 with Tk, and the project's pinned native C toolchain. Run from the repository root, in a disposable Python virtual environment with Cargo on PATH:

```powershell
python -m pip install ziglang==0.17.1
$env:THORN_CC = "python -m ziglang cc"
cargo +1.92.0 build --locked
python examples/relay/tools/install.py desktop --thorn target/debug/thorn.exe --out target/relay-desktop
python target/relay-desktop/dashboard.pyw
```

The installer checks, tests and builds a clean project, then installs the application directory with its native executable, Tk launcher, sample CSV, notices and checksums. It refuses to replace an existing destination. The directory is the portable package: copy it as a unit to a compatible computer. The recipient needs Python with Tk, not a compiler or network service. Use only trusted builds; `SHA256SUMS` can check for changes but does not identify an author. No system-wide installation, bundled Python, store, signature or automatic updates.

Choose **Open CSV** (Ctrl+O) and select `stint.csv` from the installed directory. The last lap is **1:11.100** and the best is **1:10.995**. Tab through **Target (ms)** and **Average** (1–20 laps); Enter applies both. Try 71300 and 2: the newest lap is 0.200 seconds under target and the mean of the last two is **1:11.047**. A mean is truncated to whole milliseconds. A negative gap beats the target, zero ties it. Invalid edits and bad files leave the last good recording in place.

## Install a browser preview

In a **separate** Python virtual environment, use Zig 0.14.1 for the web build and Node 24 for the TypeScript compiler. On Windows set the same `THORN_CC` as above. These tools run only at build time. Use `target/debug/thorn` on Linux. Keep `python` on PATH for the same interpreter that has the Zig package.

```sh
python -m pip install ziglang==0.14.1
npm install --ignore-scripts --no-audit --no-fund --prefix target/relay-tools typescript@5.9.3
python examples/relay/tools/install.py web --thorn target/debug/thorn.exe --tsc target/relay-tools/node_modules/typescript/bin/tsc --out target/relay-web
python target/relay-web/serve.py --port 8018
```

Open <http://127.0.0.1:8018/> in Chromium. Use Tab, Space and Enter. The host serves only the application assets and the optional read-only feed. Stop with Ctrl+C. Use the loopback server, not `file:`. With no service the saved recording still works. **Connect live** will show a retry message; **Back to offline** restores the saved data. The page needs the local server to start or reload; this isn't an offline web install.

### Observe actual Paddock data

Use a dedicated, isolated Linux x86-64 test host and disposable sample data **only**. Bring the installed web directory to it as `target/relay-web` or rebuild it there. Use the same checkout, Rust 1.92.0, GCC and a thread-safe system SQLite library as [Phase 17](../paddock). Stop any existing Relay server on the chosen port. From the repository root:

```sh
cargo +1.92.0 build --locked
(cd examples/paddock && THORN_CC=gcc ../../target/debug/thorn build)
python examples/relay/tools/demo.py --web target/relay-web --paddock examples/paddock/target/paddock --port 8018
```

Open the printed local URL and choose **Connect live**. Press Enter in the terminal once per lap. The helper starts a disposable database and the existing Paddock `trial-loopback` mode. The demo writer posts red laps, the browser only reads the latest via the observer role, and the server does not forward client-supplied identities. Neither this example nor the trial backend authenticates other local processes. Never expose them beyond loopback, point them at personal data, or use them to replace the TLS deployment. This does not complete [the independent operator trial](https://github.com/skylarryan212-maker/Thorn/issues/114).

Relay polls after each completed request, 1.5 seconds apart. The API reports the highest lap, not every lap or the team's all-time best. The live board means **observed laps only**. A repeated lap is replaced, not counted twice. A lower lap number or empty result resets the trace. A failed poll retains the prior view with a retry indicator. Disconnecting discards the live trace; it never replaces the saved recording. Opening a valid CSV also leaves live mode.

## Files, saves and upgrades

- CSV: UTF-8 with optional BOM, LF or CRLF, at most 8 KiB, header `lap,ms`, then 1–256 rows. Strictly increasing lap numbers (1–1,000,000,000) and times (10,000–1,200,000 ms). Plain decimal, no signs, spaces, leading zeroes, quoted cells or blank rows.
- One recording and one pair of settings per profile. A valid import replaces the saved recording. Windows stores it under `~/.thorn-relay/session.json`; use `--data FOLDER` for a different profile. The web app uses one 8 KiB JSON slot in local storage on the exact origin. Use a dedicated origin and trusted local account. The save is not encrypted. Clearing browser data removes it. Live laps and unsubmitted settings aren't saved. Use one writer at a time.
- Install to a **new** directory for an upgrade. Close the old app first and keep the same data path or browser profile and loopback port. The level 2 application reads the level 1 preview's laps and target, supplies the previous fixed five-lap window, and writes the upgraded format only on a successful save. Back up the profile before switching. An older build won't read newer data. On unrecognized saves the app shows a read-only sample without replacing the original. Recover a known good backup while the app is stopped or use a fresh profile.
- The previous preview is a separately compiled migration fixture from this checkout, not a historical release. Add `--level 1` to the corresponding installation command above with a new destination (`target/relay-desktop-1` or `target/relay-web-1`).

## Reproduce the acceptance checks

Use the two installed previews per target as above. Run the desktop test with Python/Tk. The native verification script builds a new native preview; Node replays the same inputs in the installed Wasm package. The Playwright check uses a separate, temporary profile and loopback test servers.

```sh
python examples/relay/tools/desktop_test.py target/relay-desktop-1 target/relay-desktop
python examples/relay/tools/verify.py --thorn target/debug/thorn.exe --web target/relay-web
python -m pip install playwright==1.58.0
python -m playwright install chromium
python examples/relay/tools/browser_test.py target/relay-web-1 target/relay-web
```

On the isolated Linux host, add `--paddock examples/paddock/target/paddock` to the browser test for the real service stop/restart exercise. Without that flag the test uses a controlled HTTP fixture, including malformed and late responses. `cargo test --locked --test relay` checks the native state command without requiring Tk, Node, a browser or a service. It is **not** a graphical test.
