# Thorn

Thorn is an experimental language for writing small, statically typed native programs in relatively few LLM tokens. The compiler is written in Rust, has no Cargo dependencies, and emits C. Thorn source uses ordinary ASCII operators, type inference and a small set of collection operations.

```
# Top ten words by frequency, then alphabetically on ties.
counts=stdin.lower.words.freq
for word,n in counts.items.sort{(-_[1],_[0])}[:10]:print(word,n)
```

## Try it

Have a preview candidate? [Install and pin it, run Laps, then stop in the Thorn source](preview/README.md). This is a trial, not a public release. To build Thorn yourself:

Install Rust with Cargo, and a GNU-compatible C compiler (`clang`, `gcc` or Zig's C driver). From the root of this checkout:

```sh
cargo run --release -- run examples/squares.th
# 55
cargo run --release -- check examples/squares.th
cargo run --release -- emit-c examples/squares.th -o squares.c
cargo run --release -- build examples/squares.th
```

The last command creates a standalone executable beside the source (`squares.exe` on Windows).

The specification describes Thorn v1, which adds errors as values, `&` parameters, fixed-width numbers, function types and modules. Until v1 is the default, compile with `--v1` (`cargo run --release -- run --v1 prog.th`). [Moving a program from v0](docs/migration-v1.md) lists the few v0 programs it rejects and how to fix them. No Python or tokenizer downloads are needed for the language when a compatible C compiler is on PATH. If none is installed, the compiler also recognizes `python -m ziglang cc` from an active Python environment. Set `THORN_CC` to select a compiler. On Unix, `THORN_CACHE` selects the parent of a private per-user build cache (an empty value uses the default). On Windows, each native build uses a private temporary workspace instead of reusing executables from disk.

On Unix, Thorn keeps up to **512 MiB** of cached executables and compiled runtimes (including precompiled headers) by default. Set `THORN_CACHE_MAX_BYTES` to a decimal byte count to change the limit; `0` removes completed entries after use. Empty or invalid values use the default. When over budget, Thorn removes entries too large to fit on their own first, then the least recently used. In-use or read-only entries and runtime directories containing unrelated files can keep the cache above its budget. The limit counts artifact bytes, not filesystem overhead, failed-build diagnostics, temporary files or unrelated files. Use a local filesystem with file locking and avoid sharing a cache with older Thorn versions that do not take locks.

For editor or build-tool integration, use:

    cargo run --release -- check --diagnostic-format json examples/squares.th

This check does not invoke a C compiler. JSON mode writes one versioned object
to stdout with a diagnostics array; a successful check returns an empty array.
Source and read errors return exit code 1. Paths and messages are JSON strings;
available source spans use one-based Unicode code-point positions. Without
the flag, check retains the human-readable stderr diagnostics.

### Build a project

With Rust and a C compiler installed, try the project tool in this checkout:

```sh
cargo install --locked --path compiler
cd examples/laps
thorn check --library --diagnostic-format=json
thorn test
thorn run -- fixtures/laps.csv
thorn build
```

The result is a JSON summary for two synthetic cars, then a standalone
executable in `target/`. Use `thorn new my-app` in an empty parent directory
to start your own. Projects use v1; passing a file path keeps the standalone
behavior described above.

For an app with a UI, [build the lap viewer](examples/lap_viewer). The desktop and
browser packages use the same Thorn timing engine. See [source distribution](docs/projects.md#sharing-source-packages)
to share a pinned library and build offline. For signed releases, one lock
across several projects and offline rollback, try the
[two-repository telemetry walkthrough](examples/workspaces).
For larger logs, [import one record at a time](examples/catalogue),
then reopen a local SQLite database to query or export the laps.
For an interactive dashboard, [install Relay](examples/relay). Save targets and
recordings offline on Windows, or follow live laps from a local Paddock preview in Chromium.
For maintenance, [inspect a pinned project and preview a checked rename](examples/strategy). The query tool never edits files.

[Project guide](docs/projects.md) · [Local HTTP example](examples/pitwall) ·
[Bounded workers](docs/tasks.md) · [Concurrent Pitwall](examples/pitwall_pool) ·
[Native bridge and dependencies](examples/bridge) ·
[Callable telemetry library for C and C++](examples/telemetry) ·
[Measured comparisons](examples/compare) · [Design and limits](docs/decisions/phase-5.md)

For numerical code, try the [500 Hz simulation and 48 kHz audio project](examples/realtime)
with [checked no-allocation kernels](docs/decisions/phase-9.md). For explicit GPU dispatch and a
CPU fallback, see the [OpenCL heat grid](examples/heat_grid) and
[transfer-inclusive measurements](docs/decisions/phase-10.md).

### Build Thorn with Thorn

An [experimental compiler written in Thorn](bootstrap) can build its own
next generation on x86-64 Linux with GCC. It is separate from the normal
optimizing compiler. See the [verification and speed comparison](docs/decisions/phase-11.md)
before choosing a compiler.

### Run a freestanding program

The default compiler can [emit a bounded RV64IM sensor step](examples/sensor)
for an emulated board with no OS, libc or heap. See [what the target supports
and how resource limits were checked](docs/decisions/phase-12.md).
The [Icicle emulator candidate](examples/icicle) boots that filter with timer
and UART I/O and imports readings into the offline catalogue. Physical-board
validation is still open.

### Checking library exports

Use `thorn check --v1 --library lib.th` to check a file without a caller. You can
also pass a program that imports it. For example, if `sample.th` contains
`use lib` and calls only `lib.valid(8)`, this command also checks `lib.bad`:

```sh
thorn check --v1 --library --diagnostic-format json sample.th
```

With `bad(x:int):str=x` on the first line of `lib.th`, the command exits with
code 1 and reports `THORN_TYPE` at `lib.th:1:16`. Change the body to `str(x)`
to return a string.

On success, text output lists checked public functions and any generic ones.
JSON adds `library.checked` and `library.generic` arrays to the usual success
object. The names are sorted and use full module paths for imports.

- The check covers the entry file and its transitive imports. It checks public
  functions with types on every parameter, including functions with no parameters.
  Return types can be inferred. Private helpers (names beginning with `_`) are
  checked when reached.
- A function with any untyped parameter remains generic. Only concrete calls
  check its body for those argument types. It stays on the generic list even
  when some calls have been checked.
- The entry file still follows program rules. To check the restrictions on a
  module's top-level statements, pass a file that imports it. Neither form runs
  initializers, generates C or needs a C compiler. Ordinary `check`, `run` and
  `build` still check functions on demand.

Start with the [language specification](spec/thorn.md), [22 worked programs](bench/tasks), the [decisions and Phase 1 review](docs/decisions/phase-1.md), or the [Phase 3 decisions](docs/decisions/phase-3.md) behind v1.

Want to contribute? Start with [CONTRIBUTING.md](CONTRIBUTING.md). [AGENTS.md](AGENTS.md) has the goals, rules and current status. The [roadmap](docs/roadmap.md) lists the capability milestones through Phase 24; [Phase 13](docs/decisions/phase-13.md) awaits an outside trial, [Phase 14](docs/decisions/phase-14.md) and [Phase 15](docs/decisions/phase-15.md) are merged, [Phase 16](docs/decisions/phase-16.md) added an offline catalogue, [Phase 17](examples/paddock) has a private service candidate awaiting an independent operator, [Phase 18](docs/decisions/phase-18.md) has an installed dashboard preview, [Phase 19](docs/decisions/phase-19.md) has opt-in compiler queries without a token-savings claim, [Phase 20](docs/decisions/phase-20.md) has opt-in local edit and build tools, and [21–24](docs/roadmap-13-24.md) remain plans.

## What we measured

- **Compactness:** Across the 22 submitted solutions and seven pinned tokenizers, Thorn used **40.9% fewer source tokens than the supplied Python and 28.4% fewer than minified Python**. The minified programs were actually run against all 66 fixtures. Jelly was shorter on aggregate. [Per-task counts, raw data and reproduction](bench/report/tokens.md).
- **Correctness:** `cargo test --workspace` runs parser/lexer tests and an integration harness for the repository’s golden programs, including the bundled small and medium fixtures for every Thorn benchmark (plus large fixtures if prepared). Positive feature tests and small/medium benchmark fixtures also run with the runtime's allocation checker. Tests are evidence for exercised paths, not a proof of memory safety.
- **Speed:** The compiler emits optimized native code, but throughput depends on the task and implementations. [Default 41-program scorecard](bench/report/current-scorecard.md) against Rust and C++: runtime, peak RAM and primed builds. The [benchmark inventory](bench/README.md) explains how to reproduce it and where to find separate app, workers and GPU runs.

## Reproduce the research

For the current 41-program scorecard, follow [the benchmark inventory](bench/README.md). The commands below also reproduce the older Phase 1 and source-token research. Use a Python virtual environment for the optional research tools. Install `bench/requirements.txt` there; Git is needed for the pinned Jelly interpreter, and tokenizer files are downloaded on first use. The runtime comparisons additionally use Node.js, Rust and C++17.

```sh
python -m pip install -r bench/requirements.txt
cargo build --release
cargo test --workspace
cargo clippy --all-targets -- -D warnings
python bench/prepare_large.py
python bench/run.py check --phase1 -l th --large
python bench/test_harness.py
python bench/tokens/report.py --check
python bench/run.py check --phase1 -l jelly --large
python bench/measure.py --phase1 --rounds 7 --output bench/.work/local-timings.json
```

A fresh checkout runs the compiler suite with the bundled small and medium cases, without fetching benchmark data. For full checks and timing, `prepare_large.py` regenerates the 22 large inputs and retrieves the 22 frozen reference outputs from the [fixture release](https://github.com/skylarryan212-maker/Thorn/releases/tag/phase-1-fixtures-v1). It verifies all 44 Phase 1 files against the checked-in SHA-256 manifest and regenerates the three large inputs for tasks 39–41. The 16 Phase 4 inputs are generated separately (see the [inventory](bench/README.md)). Use `--archive PATH` for an offline copy of the Phase 1 outputs.

If another checkout already has the large fixtures but you did not save the ZIP,
run this in the new worktree:

```sh
python bench/prepare_large.py --from-worktree ../prepared-thorn
```

This reads only the 22 Phase 1 `tests/3.out` files from the named checkout.
It regenerates the Phase 1 inputs here and checks all 44 hashes against **this checkout's**
manifest before creating missing files. The Phase 1 restore rejects missing
or changed source outputs, symlinks in those fixture paths, and conflicting
destination files. There is no download, shared cache or overwrite. The
three newer inputs are generated and hash-checked locally, not read from
the other checkout. Use separate, trusted checkouts with no concurrent
writers. This is not an atomic transaction: an interruption or disk error
can leave a partial set. Inspect any conflicting file before retrying.

The Jelly check deliberately returns a nonzero status if a fixture exceeds its 180-second limit. [See the actual coverage](bench/tasks/JELLY_NOTES.md), not just counts of solutions in the repository. Timing is not run as part of `cargo test`; use an otherwise idle machine.

Licensed under [Apache-2.0](LICENSE).
