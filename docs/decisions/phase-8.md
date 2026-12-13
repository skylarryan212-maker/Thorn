# Phase 8: applications and distribution

**Decision:** Keep one Thorn program for the [lap viewer](../../examples/lap_viewer). Ship it as a native command for a Tk desktop shell and as a WebAssembly command for a static web shell. Make dependency transfer explicit and reuse the existing v1 lock format. Original measurements on local code revision `7287fc7`, based on `bcfcb20`. These are the implementation author's checks (GPT-6.3 Astra, Max), not an independent review or CI approval.

## What runs where

- [Thorn](../../examples/lap_viewer/src/session.th) validates rows and lap order, groups cars, ranks the field, computes bests, means and gaps, and emits a JSON report. The [vendored package](../../examples/lap_viewer/vendor/pace-1-0-0) formats times. Both hosts pass the same UTF-8 text; neither reimplements lap calculations.
- Desktop: Python/Tk owns widgets, navigation, the file chooser, UTF-8 decoding and a subprocess boundary. The native executable reads stdin and returns the report. A desktop recipient needs Tk-enabled Python, not a compiler. This is not a new Thorn widget library or a signed installer.
- Browser: `thorn build --web` routes a v1 application through the existing checker and generated C to Zig's `wasm32-wasi` target at `-Oz`. The [host](../../compiler/runtime/thorn.mjs) provides the WASI preview 1 subset for arguments, stdin, stdout, stderr and exit. It starts a fresh instance per call. File selection, UTF-8 decoding, a worker with a timeout, DOM updates and recovery belong to the viewer. The selected file stays in the browser.
- This is a text-command profile, **not** general browser, WASI or native API compatibility. No host filesystem, environment, clock, HTTP, task pool or native libraries. Use modest inputs: 1 MiB stack, 128 MiB maximum linear memory, 16 MiB combined output. Memory limits do not bound CPU time or host allocations. No claim of native parity for arbitrary programs, deep recursion or very large values on a 32-bit target.
- [Source distribution](../projects.md#sharing-source-packages): `thorn pack` produces the bytes covered by the existing lock digest. `thorn fetch` checks an explicit identity and SHA-256 before staging a new versioned directory from a file or HTTPS. A reviewed lock can restore a missing vendor directory without a lock refresh. Upgrades remain explicit. Transport requires a standalone source library, no dependencies or native code; local graphs remain supported. There is no registry, automatic version selection, binary distribution protocol, publisher authentication or new install hook.

## Clean-build evidence

See [install, run and verification commands](../../examples/lap_viewer/README.md). These are measurements of one sample session (20 laps), **not** language performance benchmarks.

| Target | Engine bytes | ZIP bytes | Median ready time, 7 starts |
|---|---:|---:|---:|
| Windows 11 x64, native Zig CC | 217,600 | 112,187 | 158.6 ms |
| Debian 13 x86-64, native GCC | 66,240 | 37,540 | 139.5 ms |
| Chromium on Debian, WebAssembly | 69,718 | 50,646 | 70 ms |

Desktop ZIPs include the host, sample, instructions and license, not a Python installation. Browser ZIP includes the 3,402-byte bridge, assets and WASI libc notices. Both the Windows and Linux builds produced WASM SHA-256 `f758841eb5ee04f0b0e7858f148af186d2e0326cf15ca81add731d1dbb28e5a8`. This is not a reproducibility claim for the ZIPs or native binaries.

- Desktop: new Python process to both Tk tables populated, including launching the native program, not physical screen paint. Windows, hidden real controls: 511.7, 158.6, 161.6, 156.2, 161.1, 152.5, 155.5 ms. Linux under Xvfb: 139.5, 150.7, 150.9, 136.0, 128.6, 140.7, 129.5 ms. The first Windows launch was noticeably slower.
- Browser: navigation through two animation frames after sample rows appeared, loopback HTTP, fresh contexts in one running browser. Six 1120 px views and one 390 px view: 89, 66, 69, 87, 70, 70, 85 ms. Excludes browser launch and Internet latency. The three timing methods are not interchangeable.
- Toolchains: Rust 1.92.0 for clean builds, Zig 0.14.1 for WASM and Windows native, GCC 14.2.0 on Linux. Python 3.13.14 / Tk 8.6 / Node 24.11.1 on Windows; Python 3.12.16 / Tk 9.0 / Node 24.24.0, Playwright 1.62.0 and headless Chromium 156.0.8078.79 on Linux.

## Checks and limits

1. Clean source exports on both systems, offline Cargo builds with the toolchains preinstalled. Ran `thorn deps`, `thorn check`, `thorn test`, `thorn fmt --check` and both package targets. Verified **81/81** native vs WebAssembly output pairs on **each** OS with Node: sample, invalid inputs, Unicode, CRLF, ties, 256/257 cars, 10,000/10,001 laps and generated sessions. Comparison checks agreement; it does not turn the native result into an independent oracle.
2. Exercised extracted desktop packages and the extracted browser ZIP. Sample winner Vega 1:11.425, Comet selection, a BOM/CRLF Unicode file, invalid values, invalid UTF-8, oversize input, last good result preserved, sample restored. Automated real controls; desktop supplied chosen paths directly rather than automating the system file dialog. No visible interactive Windows user test.
3. Linux loopback HTTPS with a temporary test certificate: rejected a wrong digest, restored the correct source, stopped the server, then verified pins and rebuilt both targets offline with the original lock. Local tutorial produced `1:11.425`. No public upload, live registry or external server test.
4. Linux `cargo test --locked --workspace`: 143 passed, the optional Zig/Node test skipped by default and passed separately via `cargo test --locked --test projects browser:: -- --include-ignored`. Formatting and workspace Clippy with warnings denied passed. Viewer tests passed separately with the debug allocator and ASan/UBSan including float-cast-overflow (leak detection off). Windows: both browser tests and all three distribution integration tests passed; not the full Windows suite.
5. No native macOS GUI, Safari, Firefox or physical mobile run. No new assertions about the separate study, worker review or performance milestones.

## Independent review

A separate GPT-6.3 Astra (Max) review started from the author's clean tree, checked the compiler and host boundaries, package and lock behavior, both UI paths and their setup instructions, and made two corrections. Both regression tests failed before the fixes and passed afterward:

- A caller could reuse a byte buffer while WebAssembly was starting, changing a pending call's input. The bridge now snapshots the bytes before yielding and rejects invalid UTF-8. The test starts two calls with one reused Node Buffer and checks both results.
- The viewer could treat a car name followed by a non-breaking space as a separate car. It now rejects Unicode whitespace at either edge, preserving internal spaces.

Rechecked on Debian x86-64 with the Linux tools above:

- Formatting, Clippy with warnings denied, 143 workspace tests and the separate Zig/Node browser test passed. The browser-target checks now include indirect file access and task imports. Debug-allocator and ASan/UBSan viewer runs also passed (leak detection off for ASan).
- All 81 native/Wasm output pairs agreed. Each target also matched 86 independently computed cases covering lap arithmetic and input validation. As a separate compatibility check, compiled the 38 benchmark sources as v1 browser commands and matched both smaller reference outputs for each (76/76, ignoring trailing whitespace). This did not measure speed.
- Checked the tutorial, digest against a separately encoded package, wrong-pin rejection, HTTPS restore, offline rebuild and rejection of changed vendor sources without refreshing the lock. Tested the packaged desktop under Xvfb and the static site in Chromium.
- With the fixes, the Linux executable was 66,496 bytes (desktop ZIP 38,289); the browser module was 69,967 bytes (bridge 3,681; web ZIP 50,856). Using the same seven-start methods, median desktop readiness was 136.6 ms and browser readiness 76 ms. The Windows measurements above predate the fixes. See the pull request checks for platform CI; those jobs do not exercise the full graphical interfaces.
