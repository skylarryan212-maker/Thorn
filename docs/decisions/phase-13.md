# Phase 13: a verified local preview and source debug mode

[Tracker #85](https://github.com/skylarryan212-maker/Thorn/issues/85) ·
[Outside operator instructions](../../preview/README.md) ·
[Native rehearsal](../../.github/workflows/preview.yml)

**Release candidate, not a published release or a completed outside trial.**
The goal is for someone who did not build Thorn to get from a trusted
download to a working telemetry CLI, inspect the live program and switch
compiler versions without replacing their work.

## Decisions and limits

- Build an ordinary native Rust-hosted Thorn compiler from an archived Git
  commit. Cargo builds offline and embeds the preview identifier. Include the
  Apache license, [Laps](../../examples/laps) starter, exact target, source
  commit, and file hashes. A preview requires Python 3.12+ for the installer
  and a compatible C toolchain to build programs. The operator needs neither
  a compiler checkout nor Rust. This does not package the experimental
  Phase 11 compiler or extend its command set.
- A trusted standalone launcher verifies an independently supplied ZIP digest
  **before** opening the archive. It checks the exact file list, version, host
  and file digests, and installs side by side via staging in a private home.
  It never downloads or automatically executes a newly installed compiler.
  It rechecks the installed files against their manifest on selection. This
  catches damage, not an adversary with control of both files and manifest.
  No signatures or publisher identity are inferred. Keep the launcher,
  home, project, native tools and command environment trusted. Do not edit
  a toolchain in use.
- `thornup.py exec` selects the nearest project pin. Installing a second
  version changes no pin. Pinning and one-step rollback replace the pin file
  after successful validation; only one writer per project is supported.
  Archive contents are not copied over an existing project. This is not a
  package resolver or an automatic migration mechanism.
- `thorn doctor` compiles, links and runs a fixed, fresh native probe. It
  checks GNU cleanup support used by debug frames as well as the C driver,
  headers and linker. It does not run the project or install tools.
- `thorn debug --break src/module.th:LINE -- ARGS...` accepts one one-based
  project-relative location in loaded sources. The compiler checks the v1
  application and instruments statement expressions and block results at
  their Thorn spans, not by parsing generated C or counting lines of C.
  The native driver builds a fresh whole program with `-O0 -g
  -fno-omit-frame-pointer` in a private temporary directory. It neither reads
  an optimized executable cache nor replaces a published project binary.
  The separate [fast development build study](https://github.com/skylarryan212-maker/Thorn/issues/67)
  remains open: this is a debugger, not a speed claim or a default profile.
- Debug frames live on the actual call stack, including recursive calls.
  GNU cleanup restores the caller on normal and error returns. The one-shot
  breakpoint prints the source line (up to 180 characters); `where` prints
  the Thorn stack with internal module-qualified names; `step` stops at the
  next instrumented point, including calls; `continue` runs to completion.
  `quit` or EOF at the prompt returns 130. Stderr carries the monitor, not
  stdout. An unexecutable location is rejected before running. An executable
  location on an untaken path is reported on exit, preserving program status.
- This is a source monitor, not a DAP server or arbitrary native debugger.
  No locals, expression evaluation, attach, reverse execution, optimized
  stepping or multi-thread control. Some fused statements, synthetic jumps,
  individual subexpressions and inactive functions have no independent point.
  Debugging requires a project application with no user native bridge. The
  checked functions must not use worker tasks, `no_alloc` or Thorn stdin:
  the monitor is single-threaded and reserves stdin. Ordinary builds do not contain the debugger or its source annotations.

## Evidence and what still needs a person

On Linux x86-64 (glibc 2.41, Rust 1.92.0, GCC 14.2, Python 3.12.16):

- `cargo fmt --all -- --check` and `cargo clippy --locked --workspace
  --all-targets -- -D warnings` passed. `cargo test --locked --workspace`
  passed 158 tests; one optional WebAssembly test skipped.
- `python3 preview/verify.py` builds two separate compiler binaries from one
  revision and rehearses a fresh local install, nested project pin, missing
  tool, build/test/run, source break, four real frames, next line, identical
  JSON and unchanged release binary, upgrade and rollback. Controls include
  digest mismatch, missing version, an unrelated pinned project, preservation
  of a source edit, and refusal to use a damaged installation. Two candidate
  IDs from the same revision test switching, not compatibility across releases.
- `cargo test --locked --test preview` also exercised error propagation,
  invalid and missed breakpoints, unsupported profiles, explicit quit and
  checked overflow. It passed with GCC, GCC `-DTHORN_DEBUG_ALLOC`, GCC
  `-fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all
  -fno-pie -no-pie` with `ASAN_OPTIONS=detect_leaks=0`, and Zig 0.17.1's
  C driver on Linux. Leak checking here uses Thorn's own debug allocator.
- For all 38 tracked `bench/tasks*/*/sol.th` programs, `thorn emit-c` and
  `thorn emit-c --v1` output matched the pre-change compiler at
  `5c66a1668e8a71900724d64a95488b5961b5f899` byte for byte (76 checks).
  No claim about build or execution speed.

Native CI is configured to build and run separately on Ubuntu 24.04 x86-64, Windows Server
2022 x64 and macOS 15 Apple silicon. See the checks for the exact revision;
a Linux Zig run is **not** a Windows run. No cross-build substitutes for native
execution. The rehearsal job uses read-only checkout, no stored credentials,
no uploads, no publishing and no system changes on the operator's machine.

Keep #85 open for actual native results, a trusted
release handoff and a recorded outside operator's trial using the public
instructions. A successful workflow alone does not establish usability or
a language-stability promise.

## Independent review

A separate OpenAI GPT-6.3 Astra Max reviewer checked the candidate in
[PR #86](https://github.com/skylarryan212-maker/Thorn/pull/86) against
`5c66a16`, starting at `44ec2ad`. This is implementation review, not the
outside operator trial. It found and corrected these problems:

- A breakpoint on an executed `elif` was rejected and stepping skipped the
  second and later `while` conditions. Debug mode now marks the actual
  evaluations, including the terminating test. It avoids loop shortcuts that
  erase those stops. An earlier true arm still skips the later condition.
- Doctor output echoed the compiler command, and normal stack traces showed
  the full project directory. The probe now reports a tool family or a
  generic label and remediation, not wrapper flags or raw tool diagnostics.
  Debug traces use project-relative names; they still show source text.
- The installer classified any 64-bit x86 Linux as the glibc target. Check
  the libc family as well. Reject malformed manifest field types, wrong
  targets and mismatched inner file digests independently of the outer digest.
- The native rehearsal did not start: YAML interpreted the colon in the
  Windows wheel-install command as a mapping separator. Use a literal
  block for that command. Keep the path-filtered, read-only rehearsal
  separate from ordinary CI, with checkout pinned to the candidate head
  and no persisted credentials.

On the corrected Linux code, all four focused CLI tests passed with GCC,
the debug allocator and ASan/UBSan separately. The two-package rehearsal
passed, including refusal of mismatched packages, testing the upgraded
app, and keeping both pin fields intact when a rollback failed. The
independent review also compared all 76 ordinary emitted C outputs against
the pre-PR compiler with no differences. For native-platform results use the
checks on the reviewed revision of #86. Keep #85 open for the trusted
candidate handoff and an actual first-time operator's observations.
