# Working on Thorn

This is the handoff file for anyone who works on Thorn, AI agent or person. It covers what the project is for, what exists, how we work and what to do next. Read all of it before changing anything. Then read [spec/thorn.md](spec/thorn.md), the whole language in about 3,800 tokens, and [docs/decisions/](docs/decisions), which records why the language is the way it is.

**Keep this file true.** When you finish a roadmap item, change a rule or learn something the next person needs, update this file in the same pull request. Tick the item's box and link the evidence. At phase closeout, reconcile the roadmap, report, and tracking issue; record deferred work separately and clear stale claim labels.

## Status

| Phase | Goal | Status |
|---|---|---|
| 1. First working Thorn | Compiler, benchmark corpus, token and speed evidence | **Done**, merged 2026-12-09 |
| 2. Can models write Thorn? | Measure tokens per correct finished task on held-out work | **Done in the revised Sol-only scope**, [report](bench/report/agent-eval.md) |
| 3. Semantics v1 | Memory model, types, errors and modules for the whole roadmap | **Done behind `--v1`**, [decisions](docs/decisions/phase-3.md), [reviewed](docs/decisions/phase-3.md#review); the bugs a partial max-effort review left open were fixed in [#22](https://github.com/skylarryan212-maker/Thorn/pull/22), and [#23](https://github.com/skylarryan212-maker/Thorn/pull/23) finished its checklist ([follow-up](docs/decisions/phase-3-followup-review.md)) |
| 4. Compiler v1 | Optimizing middle end, backend choice, Rust-level speed | **Ongoing, no longer the priority** (since 2026-12-11): continuous work listed in [#38](https://github.com/skylarryan212-maker/Thorn/issues/38). 12 of 22 tasks at or below C++ in time and peak memory ([report](bench/report/phase4-cpp-parity.md), [#30](https://github.com/skylarryan212-maker/Thorn/pull/30)), and 11 of 22 at or below Rust, with six larger tasks and build times added ([report](bench/report/phase4-rust-parity.md), [#33](https://github.com/skylarryan212-maker/Thorn/pull/33)); builds at or below C++ on 38 of 38 tasks and Rust on 27 of 38, with ten more tasks ([report](bench/report/phase4-build-time.md), [#36](https://github.com/skylarryan212-maker/Thorn/pull/36)); run time 1.35× Rust's over the 38 tasks (from 1.45×) and 12 tasks at or below Rust in time and memory ([report](bench/report/phase4-run-time.md), [#37](https://github.com/skylarryan212-maker/Thorn/pull/37)); [architecture proposal](docs/decisions/phase-4-architecture.md) recorded, [independent review of the current path](docs/decisions/phase-4-architecture-review.md) complete; [optimization follow-up](docs/decisions/phase-4-followup-review.md) for [#34](https://github.com/skylarryan212-maker/Thorn/issues/34) |
| 5. Usable | Standard library in Thorn, C interop, build tool, formatter, language server | **Done and independently reviewed**, [#54](https://github.com/skylarryan212-maker/Thorn/pull/54); [guide](docs/projects.md), [scope and review](docs/decisions/phase-5.md) |
| 6. AI learnability at scale | The headline claim, measured on realistic multi-file work | **First study independently checked; broader work open**: Claude agents finished 160 of 161 milestones of two projects in Thorn, Rust and Python; Thorn cost more tokens per accepted milestone than Python with both models and than Rust in three of four cases ([report](bench/report/phase6-long-sessions.md)) |
| 7. Concurrent services | Bounded workers and HTTP services | [Measured](docs/decisions/phase-7.md); [service review and native evidence](docs/decisions/phase-17.md#phase-7-review) for #69 |
| 8. Applications and distribution | [Lap viewer](examples/lap_viewer), WebAssembly and source packages | [Implemented, measured and independently reviewed](docs/decisions/phase-8.md#independent-review) |
| 9. Predictable numerical kernels | [Fixed-step simulation and audio](examples/realtime) | [Implemented, measured on Linux and independently reviewed](docs/decisions/phase-9.md#independent-review) |
| 10. Accelerated compute | [Heat grid](examples/heat_grid) | [Implemented, measured on Windows and independently reviewed](docs/decisions/phase-10.md#independent-review) |
| 11. Self-hosting | [Standalone compiler](bootstrap) | [Experimental: Linux x86-64 with GCC](docs/decisions/phase-11.md) |
| 12. Constrained and freestanding targets | [RV64IM sensor filter](examples/sensor) | [Emulated without OS or heap; independently reviewed](docs/decisions/phase-12.md#independent-review) |
| 13. Preview toolchain | [Install, pin and debug Laps](preview/README.md) | [Independently reviewed candidate](docs/decisions/phase-13.md#independent-review); keep [#85](https://github.com/skylarryan212-maker/Thorn/issues/85) open through the [outside trial](https://github.com/skylarryan212-maker/Thorn/issues/88) |
| 14. Reusable libraries | [Typed C exports and telemetry hosts](examples/telemetry) | [Independently reviewed](docs/decisions/phase-14.md#independent-review), merged in [#89](https://github.com/skylarryan212-maker/Thorn/pull/89) |
| 15. Release workspaces | [Versioned telemetry dependencies](examples/workspaces) | [Independent review](docs/decisions/phase-15.md#independent-review); merged in [#92](https://github.com/skylarryan212-maker/Thorn/pull/92) |
| 16. Reliable data applications | [Offline telemetry catalogue](examples/catalogue) | [Independently reviewed](docs/decisions/phase-16.md#independent-review), merged in [#105](https://github.com/skylarryan212-maker/Thorn/pull/105) |
| 17. Deployable web service | [Streaming Paddock API](examples/paddock) | [Candidate and evidence](docs/decisions/phase-17.md); keep [#106](https://github.com/skylarryan212-maker/Thorn/issues/106) open for the independent operator trial |
| 18. Interactive applications | [Relay desktop and browser dashboard](examples/relay) | [Installed preview and evidence](docs/decisions/phase-18.md) under [#120](https://github.com/skylarryan212-maker/Thorn/issues/120) |
| 19. Agent tooling | [Compiler queries and checked rename previews](docs/decisions/phase-19.md) | Opt-in tooling candidate; matched agent cost trial not run under [#57](https://github.com/skylarryan212-maker/Thorn/issues/57) and [#58](https://github.com/skylarryan212-maker/Thorn/issues/58) |
| 20. Edit and build speed | [Opt-in edit loop and native dev profile](docs/decisions/phase-20.md) | Keep the default whole-program/C path; no new native-artifact cache ([#124](https://github.com/skylarryan212-maker/Thorn/issues/124)) |
| 21. Numerical computing | [Typed worker chunks and reusable OpenCL trays](docs/decisions/phase-21.md) | CPU and one validated physical GPU family; keep [#126](https://github.com/skylarryan212-maker/Thorn/issues/126) open for wider device qualification |
| 22. Firmware on a physical board | [Icicle interval recorder and catalogue replay](examples/icicle/README.md) | [Emulator candidate](docs/decisions/phase-22.md); actual board/independent operator evidence remains open in [#128](https://github.com/skylarryan212-maker/Thorn/issues/128) |
| 23. Resource limits and diagnosable systems | [Bounded local collector](examples/collector/README.md) | [Desktop candidate](docs/decisions/phase-23.md) in [#130](https://github.com/skylarryan212-maker/Thorn/issues/130); no physical or process-wide budget claim |
| 24. Release readiness and ecosystem | [Private release rehearsal](preview/RELEASE-REHEARSAL.md) | [Candidate boundaries](docs/decisions/phase-24.md) in [#132](https://github.com/skylarryan212-maker/Thorn/issues/132); no stable release, independent trials still open |

**Phase status:** [Phase 5](#phase-5-usable-for-real-software) is complete. [Phase 6](#phase-6-ai-learnability-at-scale) has its first long-session study ([report](bench/report/phase6-long-sessions.md)), whose public evidence was independently checked in [#91](https://github.com/skylarryan212-maker/Thorn/pull/91); more models and cheaper ways to learn Thorn remain ([#56](https://github.com/skylarryan212-maker/Thorn/issues/56)). Phase 4 stays open as continuous work: [#38](https://github.com/skylarryan212-maker/Thorn/issues/38) tracks performance. [#39](https://github.com/skylarryan212-maker/Thorn/issues/39) added a configurable Unix build cache budget. Keep the independent Phase 4 architecture and optimization reviews separate ([#24](https://github.com/skylarryan212-maker/Thorn/issues/24), [#34](https://github.com/skylarryan212-maker/Thorn/issues/34)).

**Phase 4 so far.** Optimization inside the existing C backend went ahead of the architecture review, toward the owner's working milestone: at or below C++ in both time and peak memory on 12 of the 22 tasks, with the benchmark programs unchanged. It [is reached](bench/report/phase4-cpp-parity.md), merged in [#30](https://github.com/skylarryan212-maker/Thorn/pull/30). The next, the same against Rust, stands at 11 of 22 after [#33](https://github.com/skylarryan212-maker/Thorn/pull/33), which also added six larger tasks and build-time measurement ([report](bench/report/phase4-rust-parity.md)); builds were the largest remaining gap, at 1.47× rustc's time. [#36](https://github.com/skylarryan212-maker/Thorn/pull/36) compiles programs against a runtime compiled once and splits large programs in two files compiled in parallel: builds now take 0.85× Rust's time and 0.53× C++'s over 38 tasks, at or below Rust on 27 and C++ on all 38 ([report](bench/report/phase4-build-time.md)); run time is now the gap, at 1.45× Rust's. [#37](https://github.com/skylarryan212-maker/Thorn/pull/37) runs more loops without their checks (several lists, affine indexes, ASCII characters, carried recurrences), reads `s.split.map{int(_)}` in one pass and reads once-assigned top-level numbers as constants: run time falls to 1.35× Rust's over the 38 tasks and from 1.77× to 1.50× on the 16 larger ones, with 12 tasks at or below Rust in time and memory ([report](bench/report/phase4-run-time.md)); a differential test, `bench/guardfuzz`, checks the loops against a compiler that keeps every check. See the [independent optimization review](docs/decisions/phase-4-followup-review.md) for [#34](https://github.com/skylarryan212-maker/Thorn/issues/34) and its limits. The bugs that the [max-effort review](docs/decisions/phase-3.md#a-max-effort-review-stopped-early) left open, as the review rules require, were fixed in [#22](https://github.com/skylarryan212-maker/Thorn/pull/22) (issues #16–#20), and [#23](https://github.com/skylarryan212-maker/Thorn/pull/23) finished the areas it did not reach (issue #21); the [follow-up review](docs/decisions/phase-3-followup-review.md) records what was checked and the limits of that evidence. Making v1 the default is the owner's call. The [long-session study](bench/report/phase6-long-sessions.md) ran separately and was not a prerequisite.

The first plan agreed with the owner had seven phases: 0 Measure, 1 Syntax, 2 Semantics, 3 Compiler v0, 4 Usable, 5 AI test, 6+ Domains. Phase 1 delivered the first two, plus first versions of the semantics and the compiler, so the rest were renumbered as above. The short-task AI test moved forward to establish a baseline before the language grew.

## The goal

Thorn is meant to become an open-source, general-purpose programming language designed for AI to write, understand, maintain and optimize software. Human readability is not a design constraint. The founding brief sets five objectives:

1. **Extreme token efficiency.** Express the same functionality in far fewer LLM tokens than Rust, C++, Python or JavaScript. Approach or beat golfing languages such as Jelly while staying a serious language. Count real tokenizer tokens, not characters or lines, across the whole lifecycle: writing, reading, changing and debugging code.
2. **Native performance.** Compile to optimized machine code with speed comparable to or better than optimized Rust and C++, and competitive memory use. High-level features must not add hidden runtime cost.
3. **Freedom and control.** An AI must be able to build almost anything, with precise control over performance and resources where it matters. The long-term domains are command-line tools, web servers, desktop apps, game engines, physics simulations, audio engines, embedded systems, operating systems, GPU computing and web frontends. The design must reach all of them without a fundamental redesign.
4. **Safety and reliability.** Catch as many classes of error as possible before the program runs, with guarantees at least as strong as memory-safe systems languages, without needless restrictions or overhead. Memory safety is not full correctness; work on both.
5. **Easy for AI.** A model that has never seen Thorn should learn it quickly, then write correct, sophisticated software with little extra context. Compactness that causes confusion, errors or retries is a loss.

The brief also asks for the following:
- Treat no inherited convention as sacred.
- Base decisions on research and measurement.
- Make benchmarks rigorous, reproducible and fair: equivalent functionality, no cherry-picking, and measured results kept apart from ambitions.
- Build an open-source project of production quality.
- Aim at substantial software, not puzzles or microbenchmarks.

**Agreed with the owner:**
- Density is a primary goal.
- The main metric is **total tokens per correct finished task**. Source tokens are a secondary measure: they count only when the code is also correct.
- Take Jelly's mechanisms (big builtins, chaining, implicit arguments) and spell them with common ASCII tokens. Rare glyphs cost more tokens per symbol.
- Work in phases. Each ends with evidence, and the hard decisions get an independent review.

## How we work

[CONTRIBUTING.md](CONTRIBUTING.md) is the contributor-facing policy, including PR evidence, AI disclosure, and merge requirements.

### Picking up work

1. Pull `main` and run the tests ([commands](#commands)).
2. Check [the coordination rules](CONTRIBUTING.md#coordinating-work) and the linked issues before picking up a roadmap item. Claim an unowned, ready issue before substantial work and use a branch named after it, such as `phase-2/ci`. The roadmap is not an assignment list.
3. Commit in small logical steps. Write the subject in the imperative ("Add ..."); the body says what changed and why.
4. Open a pull request to `main` with the evidence: test output, numbers, links. Start with what set the work in motion: the goal the person who asked for it set out to achieve, in a sentence or two, not their exact words. Write it in plain language: lead with what changed and what it means, then the details.
5. Update this file in the same pull request.

Never push to `main` directly or rewrite its history.

### Review checkpoints

The working model does the building. Hard decisions that are expensive to undo also get an independent review by **Fable 5.2** (`claude-fable-5-2`):

| Checkpoint | When | Status |
|---|---|---|
| Syntax choice and token results | End of Phase 1 | Done: [docs/decisions/phase-1.md](docs/decisions/phase-1.md) |
| AI-learnability results | End of Phase 2; final results in Phase 6 | [Scoped Sol evidence cross-check complete](bench/report/agent-eval.md); [Phase 6 long sessions](bench/report/phase6-long-sessions.md): public evidence independently checked in [#91](https://github.com/skylarryan212-maker/Thorn/pull/91) (no Fable review was run) |
| Memory model and type system | Phase 3 | Done, approved after fixes: [docs/decisions/phase-3.md](docs/decisions/phase-3.md#review). A later max-effort review was stopped early: it fixed five bugs and left eight open, and six of its suspicions proved true ([list](docs/decisions/phase-3.md#a-max-effort-review-stopped-early)). [#22](https://github.com/skylarryan212-maker/Thorn/pull/22) fixed those, and [#23](https://github.com/skylarryan212-maker/Thorn/pull/23) finished its checklist ([follow-up](docs/decisions/phase-3-followup-review.md)) |
| Compiler architecture | Before separate compilation | [Proposal](docs/decisions/phase-4-architecture.md) reviewed for the [current whole-program path](docs/decisions/phase-4-architecture-review.md) by Astra, not Fable. Keep the Fable gate before any move to separate compilation. [#24](https://github.com/skylarryan212-maker/Thorn/issues/24) |
| Phase 4 optimizations in [#30](https://github.com/skylarryan212-maker/Thorn/pull/30), [#33](https://github.com/skylarryan212-maker/Thorn/pull/33), [#36](https://github.com/skylarryan212-maker/Thorn/pull/36) and [#37](https://github.com/skylarryan212-maker/Thorn/pull/37), whose guarded loops remove safety checks | Before more Phase 4 work builds on them | [Independent review, corrections and limits](docs/decisions/phase-4-followup-review.md), [#34](https://github.com/skylarryan212-maker/Thorn/issues/34) |
| Any result that looks too good | Any time | As needed |

For #34, see the [compiler behavior review and raw scorecard checks](docs/decisions/phase-4-optimization-review.md).
Four regressions have tests and fixes. The [independent follow-up](docs/decisions/phase-4-followup-review.md) records additional corrections and their verification limits.

Give the reviewer the code, data and reproduction commands, **not your conclusions**, so your reasoning does not anchor its judgment. Ask it to attack fairness, evidence and design. Record its verdict and the fixes in `docs/decisions/`, and fix what it finds before the next phase starts. Routine work needs no review: tests, benchmark programs, the standard library, tooling and bug fixes.

### Rules for evidence

- No claim without a measurement. Every document keeps measured results, theory and ambitions apart.
- Count tokens on whole programs with all seven pinned tokenizers in [bench/tokens/registry.py](bench/tokens/registry.py). Compare totals, not averages of percentages.
- Write baselines the way a strong engineer would ship them in that language ([bench/tasks/README.md](bench/tasks/README.md)), and keep the automatically minified Python control. Never weaken a baseline to make Thorn look better.
- Expected outputs come from agreement between independent implementations (`bench/run.py consensus`). Never edit an expected output to make a solution pass.
- Validate language decisions on **held-out** tasks, frozen before anyone solves them in Thorn. Disclose any builtin added while solving a measured task.
- Time only on an idle machine, with every language on the same machine in randomized order ([default benchmark setup](bench/README.md)). Never compare timings across machines.

### Engineering rules

- Before every pull request, `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings` and `cargo test --workspace` must be clean. If you touched `bench/`, also run `python bench/test_harness.py` and `python bench/tokens/report.py --check`.
- Every language change updates [spec/thorn.md](spec/thorn.md) in the same pull request and adds golden tests:
  - `tests/run/NAME.th`, with its exact output in `NAME.out`
  - `tests/panic/NAME.th`, with a `# panic: message` line (exit code 101) or `# exit: N`
  - `tests/fail/NAME.th`, with a `# error: message` line

  Programs with expected output also run under the debug allocator, which fails with exit code 102 on leaks, double frees and use of freed memory.
- Generated C has no undefined behavior: arithmetic is checked, indexes are bounds-checked and evaluation order is defined. Runtime errors exit with code 101. Phase 3 found a use-after-free that broke this rule (fixed in `8e0ff6c`), so after changing how the backend moves or releases values, also run the golden suite under the sanitizers ([commands](#commands)).
- Ordinary generated list getters compute the checked index before accessing the list data.
- The compiler has no Cargo dependencies. Adding one needs a decision record.
- The spec is the price of teaching Thorn to a model: 3,857 tokens for v1 (mean of the pinned tokenizers), up from 2,835 for v0. The version the Phase 3 pilot read was 3,766, and 5,151 with Claude's tokenizer. A feature must earn its spec tokens; [docs/decisions/phase-3.md](docs/decisions/phase-3.md) lists what each v1 feature costs.
- Compiler errors are part of the language for AI users. Each says what is wrong, where and how to fix it. A Python name gets the Thorn spelling, so `append` points to `push`.
- On Windows, shell heredocs can mangle backslashes in Rust and C escapes. Edit such files with a file-editing tool instead.

### Decisions that belong to the owner

Ask the repository owner before any of these:
- spending money, for example on paid model APIs or cloud machines
- choosing the first flagship program: a command-line tool, a game or a web server
- changing the license (Apache-2.0) or the name, publishing releases or announcing results
- setting the priority order when objectives conflict

No priority order has been set yet. Until there is one, never give up memory safety or defined behavior outside explicit unsafe code, and let tokens per correct finished task decide between the remaining options.

Never write API keys into files, commits or chat. The owner sets them as environment variables.

## What exists

### Repository map

```
compiler/              the thorn compiler: Rust, no dependencies
  src/main.rs          command line: run, build, check, emit-c
  src/lexer.rs         indentation and string interpolation
  src/parser.rs        recursive descent into the AST (ast.rs)
  src/modules.rs       v1 modules: loads every file a program uses and merges them into one
  src/check.rs         type inference and monomorphization (check_builtins.rs, types.rs)
  src/tir.rs           typed IR handed to the backend
  src/codegen/         C emission; templates.rs holds the per-type list, map and set code
                       guarded.rs versions proven loops over lists and ASCII strings (affine indexes,
                       carried recurrences); narrow.rs keeps int tables 32-bit;
                       folds.rs counts and sums a list that is only measured instead of building it
                       split_prefix.rs proves closed split uses; borrowed map-key spans avoid temporary Strings only on eligible updates
  src/format.rs        format specs such as {x:.2f}; diag.rs renders diagnostics
  src/driver.rs        finds a C compiler (THORN_CC, clang, gcc, cc, Zig), caches builds and compiles the
                       runtime once per compiler and flags (thorn_rt.o and, for GCC, a precompiled header)
  src/parts.rs         splits a program's C in two files that compile in parallel (map insertion and sorts)
  runtime/thorn_rt.h   C runtime: strings, checked math, panics, debug allocator; pasted whole into a
                       program, or used as a header (THORN_RT_DECL) against its compiled object (THORN_RT_IMPL)
  tests/golden.rs      runs everything in tests/ and every benchmark solution
spec/thorn.md          the language reference: what a model reads to learn Thorn (v1; v0 is at 9be90f7)
tests/                 golden tests: run/, panic/, fail/; the same under tests/v1/ for --v1
examples/              small example programs
bench/README.md        current benchmark inventory, setup and comparison profiles
bench/                 benchmark corpus and tools
  tasks/NN-name/       task.md, tests/*.in and *.out, sol.{py,js,rs,cpp,jelly,th}
  tasks-phase4/NN-name/ sixteen larger Phase 4 tasks (23-38): sol.{py,rs,cpp,th}; tests/3.in is generated
  tasks-extended/      default scorecard tasks 39–41; generated large inputs
  features/            pairs of programs doing the same work the v0 way and the v1 way
  compare.py           times another compiler against this one, v0 against v1, and reference-count variants
  run.py               build, check and time solutions; derive outputs by consensus
  measure.py           paired, randomized timing; summarize_timings.py renders it
  guardfuzz/           Rust tool: random programs run by two compilers, to test guarded loops
  scorecard/           Rust tool: run time, peak memory and build time of every task against C++ and
                       Rust; its gen-inputs binary writes the Phase 4 tasks' large inputs from
                       inputs.rs, which the golden test also includes
  tokens/              tokenizer registry, counter, report generator, syntax probe
  report/              published evidence: tokens, timings, Jelly outcomes
  gen_inputs.py        deterministic test inputs
  prepare_large.py     verifies Phase 1 fixture hashes and prepares tasks 39–41
  jelly_utf8.py        runs the pinned Jelly interpreter with UTF-8 output on every OS
  test_harness.py      tests for the benchmark tools themselves
eval/                  Phase 2 agent evaluation; eval/phase3/ holds the Phase 3 learnability pilot, eval/phase6/ the Phase 6 long-session study
docs/decisions/        decision records
docs/research/         syntax probe measurements
docs/migration-v1.md   moving a program from Thorn v0 to v1
```

### The language today (v0)

- Statically typed with full inference. Parameters without annotations are generic: each combination of argument types gets its own compiled copy.
- Python-like meaning with dense syntax: one-space indentation, `f(x)=...` definitions, `c?a:b`, brace lambdas `{_*2}`, method chains where `a.f(b)` means `f(a,b)`, and records and enums with exhaustive `match`.
- Lists, maps, sets, tuples and strings, with a large builtin vocabulary (`freq`, `group`, `sort{key}`, `heappush`, `transpose` and more).
- Values never alias. Assignment copies a value in O(1) through reference counting and copy-on-write, and a value with a single owner is changed in place. There is no null, no pointer and no garbage collector.
- `int` is 64-bit with checked overflow and `float` is 64-bit. Indexes are bounds-checked. Runtime errors stop the program with exit code 101.
- A program is one file. It reads stdin, its arguments and files, and prints or writes files.

### Thorn v1, behind `--v1`

Phase 3 added these, each with a [decision record](docs/decisions/phase-3.md):

- Errors as values: `T!E` with `Ok`/`Err`; `x?` passes an error up, and `x??y` falls back (also `??continue`, `??break`, `??return x`). Bad data (a malformed number, a missing key or index, a failed `read`) becomes an `Err(str)` under `?`, `??` or a `match` with `Ok`/`Err` arms, and still panics without them; each catches only the operation it follows. Bugs always panic.
- `&` parameters change the caller's variable in place (`add(&xs,v)`, called as `add(&ys,1)` or `ys.add(1)`). One call cannot pass the same variable with `&` twice, even through different elements or fields; tuple assignment takes places instead: `xs[i],xs[j]=xs[j],xs[i]`.
- Fixed-width numbers `i8` `i16` `i32` `u8` `u16` `u32` `u64` `f32`. Overflow is checked; `+% -% *% <<%` wrap.
- Function types `A->R` and `(A,B)->R`, so different functions can share a list, map, field or variable.
- Modules: `use geo` loads `geo.th`, `use util.text as t` loads `util/text.th`; names are qualified (`geo.area`), `_` makes a name private, and a module's values are constants.

A v0 program either means the same under `--v1` or fails to compile with the fix in the error. Five kinds of v0 program are refused, and two spellings that no working v0 program uses now mean something ([docs/migration-v1.md](docs/migration-v1.md)). Every v0 golden test, example and benchmark solution gives the same result under `--v1`. Concurrency is designed and measured but not built.

### How the compiler works

`source → lexer → parser (AST) → modules (v1) → checker → typed IR → C → C compiler → native executable`

- The checker runs soft passes, which defer anything not yet known, then a hard pass that reports errors.
- [`thorn check --v1 --library FILE.th`](README.md#checking-library-exports) also checks uncalled public functions with declared parameter types in the entry file and its imports. Generic exports still require real calls. The [CLI tests](compiler/tests/diagnostic_cli.rs) cover #25.
- The C backend specializes every operation for its concrete types. Values are reference counted; temporaries belong to scope frames and are released when their scope ends.
- Release builds take blocks of up to 512 bytes from free lists per 16-byte size class (`runtime/thorn_rt.h`). ASan and MSan builds, `-DTHORN_PLAIN_MALLOC` and the debug allocator use malloc for every block, so a golden run under UBSan alone is the sanitizer run that covers the free lists.
- `thorn run` caches builds by a hash of the generated C, the options and the C compiler.
- On Unix a program is compiled against the runtime compiled once, like Rust's standard library:
  the runtime's out-of-line functions in `thorn_rt.o`, and for GCC the header precompiled, cached per
  runtime text, C compiler and flags. A program with map insertion or sorts is split in two C files
  compiled at the same time (`parts.rs`). `THORN_WHOLE=1` compiles the runtime and program as one
  file, as Windows and the debug allocator always do.
- On Unix, completed executables and runtime bundles share a 512 MiB LRU budget
  ([#39](https://github.com/skylarryan212-maker/Thorn/issues/39)). Override it in bytes with
  `THORN_CACHE_MAX_BYTES`. The [cache tests](compiler/tests/build_workspace.rs) exercise repeated
  edits, parallel publishers, active readers and unexpected files.
- With `--v1`, the modules pass loads every file the program uses, prefixes each module's names and merges the files, so the checker and backend still see one program. Runtime errors map line numbers back to each file.

### Phase 1 deliverables

- [x] Token harness with seven pinned tokenizers, and a syntax probe ([docs/research/syntax-probe.md](docs/research/syntax-probe.md))
- [x] 22 tasks, from FizzBuzz to n-body, with specs, generated inputs and consensus outputs
- [x] Solutions in Python, JavaScript, Rust, C++, Jelly and Thorn, plus a minified-Python control
- [x] Spec v0 and the compiler, with golden tests and the debug allocator
- [x] Reports: [tokens](bench/report/tokens.md), [timings](bench/report/timings.md), [Jelly outcomes](bench/tasks/JELLY_NOTES.md), [decisions and review](docs/decisions/phase-1.md)

### Phase 1 results (measured)

**Tokens.** Totals for all 22 programs, mean of seven tokenizers:

| Thorn | Python minified | Python | JavaScript | Rust | C++ | Jelly |
|---|---|---|---|---|---|---|
| 3,250 | 4,536 | 5,496 | 6,288 | 7,915 | 8,589 | 2,129 |

- Thorn uses 40.9% fewer tokens than Python and 28.4% fewer than minified Python. It is smaller than minified Python on 21 of 22 tasks; n-body is the exception.
- Jelly is 35% smaller than Thorn overall. Thorn is already smaller than Jelly on five tasks: 03-reverse-words and the applications 13, 15, 16 and 17.
- Jelly wins by 4–12× on algorithmic puzzles (02-primes, 06-rle, 19-life). It does this mostly through atoms that are whole algorithms (`ÆR` lists the primes up to n, `Œr` run-length encodes) and through implicit vectorization.

**Speed.** Measured on one idle Linux VM: 770 runs, compilation excluded, taken before the last correctness fixes.
- Thorn is 4.2× faster than Python and 4.8× faster than Node (geometric means).
- It runs at only 0.62× the speed of C++ and 0.51× that of Rust.
- The largest gaps against Rust:
  - 11-spiral, 16×: the Thorn solution uses a slower rotate-and-transpose algorithm
  - 20-shortest-path, 3.3×
  - 15-log-analyzer, 3.1×
  - 05-palindromes, 2.9×
  - 13-word-freq, 2.4×

**Correctness.** Thorn, Python, JavaScript, Rust and C++ each pass all 66 fixtures. Jelly passes 63 of 66; three large inputs time out.

### Known gaps

- **Limits of the Phase 3 reviews.** A max-effort review, stopped early, left eight bugs open, and six of its suspicions were confirmed afterwards; three were blocking (an operand read after a later operand's side effects, an overflowing list size, a stack over-read in float formatting). [#22](https://github.com/skylarryan212-maker/Thorn/pull/22) fixed them (issues [#16](https://github.com/skylarryan212-maker/Thorn/issues/16) to [#20](https://github.com/skylarryan212-maker/Thorn/issues/20)), except that a function which also reads a top-level `x` still copies it in `x=f(x)`; that limit is now documented. [#23](https://github.com/skylarryan212-maker/Thorn/pull/23) reviewed what the first review did not reach (issue [#21](https://github.com/skylarryan212-maker/Thorn/issues/21)) and fixed what it found. Its [follow-up record](docs/decisions/phase-3-followup-review.md) lists what remains unchecked: no native Windows or macOS run, no hostile-input security testing and no coverage guarantee. A security issue was reported privately, as SECURITY.md asks.
- **Smaller final source has not reliably meant fewer tokens per finished task.**
  - In the scoped [Phase 2 run](bench/report/agent-eval.md), one OpenAI model (GPT-6.2 Sol) solved all 50 task-language cells. Thorn's final source was 36.5% smaller than Rust's, but Thorn cost 20.7% more native tokens per correct program, almost all of it the 2,801-token guide given with each Thorn task.
  - In the [Phase 6 long sessions](bench/report/phase6-long-sessions.md), Claude Sonnet 5.5 and Haiku 5.5 agents in Claude Code grew two projects. 160 of 161 milestones were accepted, the miss in Python. Per accepted milestone, Thorn cost Sonnet 1.78× Rust and 1.43× Python on one project and 2.26× and 1.24× on the other; it cost Haiku 0.79× Rust and 1.41× Python, then 1.88× and 3.86×. Its source was 27–42% smaller than Rust's, but Sonnet made more calls, and reference input is estimated, not independently tokenized by category.
  - Other model families, larger projects, JavaScript and C++ are unmeasured; see [#56](https://github.com/skylarryan212-maker/Thorn/issues/56).
- **The spec is a fixed cost.** At 3,857 tokens for v1 (2,835 for v0), it is larger than all 22 Thorn programs together (3,252).
  - In a long session it is paid on every call after it is read: in Phase 6, the estimated reference share for Sonnet on laps was 299k tokens per run, 16% of the full-reference group’s total. The short-reference group used 11% fewer tokens per accepted milestone; both passed all cases.
  - Thorn saves about 100 tokens per program against Python, so the spec pays for itself only when a session reads or writes much more code than one small program.
  - The evaluation must therefore include large and multi-step work.
  - Making models learn Thorn more cheaply is part of the problem.
- **Risk of overfitting.** Some builtins (`heappush`, `heappop`, `transpose`) were added while solving the measured tasks.
- **The Phase 3 pilot found the same for v1 against v0.** Claude Haiku 5.5 and Sonnet 5.5 solved seven short tasks written for the v1 features ([report](bench/report/phase3-pilot.md)).
  - v1 programs were 4.4% (Haiku) and 5.2% (Sonnet) shorter, almost all of it on the one task whose errors pass through every level. Without that task, they were 3.3% longer and 1.3% shorter.
  - Reading the larger spec raised Sonnet's tokens per correct program by 18.8%. Haiku's rose 19.7%, mostly because it solved one task fewer.
  - The answers rarely used `&` or fixed-width numbers and never used function types, so the pilot says little about how well models learn those.
- **Measured since Phase 4:** peak memory and build time, by [bench/scorecard](bench/scorecard/src/main.rs). Claude's tokenizer was measured through Claude Code subagent usage in the [Phase 3 pilot](bench/report/phase3-pilot.md#claudes-tokenizer): Thorn uses 41.8% fewer tokens than Python and 62.0% fewer than Rust.
- Hosted CI status is visible on pull requests; see [the workflow](.github/workflows/ci.yml).
- **Missing from the language** (v1 adds modules, recoverable errors and fixed-width numbers behind `--v1`):
  - interfaces for generic code
  - concurrency: designed and measured in [docs/decisions/phase-3-concurrency.md](docs/decisions/phase-3-concurrency.md), not built
  - C interop, unsafe code and raw memory
  - reference types for shared mutable structures, and closures that keep changing state
  - a standard library beyond the builtins
- **Known limits of v1.** [docs/decisions/phase-3.md](docs/decisions/phase-3.md#deferred-and-to-which-phase) lists each with the phase that decides it. The main ones:
  - The `&` rule for top-level variables, type inference across modules and the checking of generic functions all need the whole program. Functions that nothing calls are not checked. Separate compilation must revisit all of this.
  - Changing a loop variable or a `match` binding changes only a copy, and nothing warns yet.
  - Deep recursion ends the program with a signal instead of a panic message.
- **Speed against C++ and Rust**: see the [current 41-task scorecard](bench/report/current-scorecard.md). The historical [Phase 4 guarded-loop report](bench/report/phase4-run-time.md) found: over the 22 Phase 1 tasks, 1.03× C++'s time and 0.59× its peak memory, and 1.25× Rust's time and 0.75× its memory (geometric means); 11 tasks are at or below Rust in both. On the 16 larger Phase 4 tasks, 1.50× Rust's time and 1.49× its memory, and one (knapsack) is at or below Rust in both. The report gives the causes: checked arithmetic where Rust's release builds wrap, input kept as one string per line or token, loops the guarded-loop proof does not cover, 64-bit int lists, allocation per element.
- **Historical build time ([Phase 4 build study](bench/report/phase4-build-time.md)):** 0.85× Rust's and 0.53× C++'s over 38 tasks, at or below Rust on 26 in that run (27 with maze measured over nine builds) and C++ on all 38. The first build on a machine also compiles the runtime (about 0.5 s).
- **Performance:** read-only parameters are borrowed and `x=f(..x..)` hands the value over, but locals, loop variables and temporaries still count references, and nothing removes copy-on-write checks outside loops that the guarded-loop proof accepts (no elision or uniqueness analysis). That proof covers loops over several lists with affine indexes, ASCII character comparisons and carried recurrences, but not loops that only read, call anything or index by a value read from a list. There is no optimizing IR between the typed IR and C. Two v1 features cost time ([phase3-runtime.md](bench/report/phase3-runtime.md)):
  - Calls through function values cannot be inlined: 1.42 times as long as a branch on independent calls.
  - Results passed up through real calls take 1.20 times as long as v0's sentinel values. Half of that is a stack-protector check, which zeroing the result temporaries brings in.

## Roadmap

### Phase 2: Can models write Thorn?

**Status:** Completed in the revised Sol-only, short-task scope. The [report and anonymized data](bench/report/agent-eval.md) merged in [PR #11](https://github.com/skylarryan212-maker/Thorn/pull/11). [Issue #7](https://github.com/skylarryan212-maker/Thorn/issues/7) tracks the completed scope.

- [x] Freeze the benchmark compiler at `5e314468b35cb3e51d96510554c45de4dddf127f`. No release tag was made for this evaluation.
- [x] Add the [evaluation tooling](eval/README.md), isolated grading, and cross-platform CI. Prepare a private 30-task corpus with a 20/10 development/confirmation split.
- [x] Evaluate Sol on 10 held-out tasks across Thorn, Rust, Python, JavaScript, and C++. All 50 answers passed first try. Thorn source used 36.5% fewer tokens than Rust; gross native tokens per correct solution were 20.7% higher in this cold, tool-free setting.
- [x] Publish the scoped results and cross-check receipts and paired grading. This was an evidence review, not an external replication or a Fable run.

The original repeated multi-model plan (frontier API plus two local models) was superseded for this milestone, not completed. No repairs were needed in the scoped run, so repair performance was not measured. No compiler fixes were selected from the held-out results. Do not reuse these tasks as fresh confirmation of later changes.

### Phase 3: Semantics v1

**Status:** Done behind `--v1`. [docs/decisions/phase-3.md](docs/decisions/phase-3.md) summarizes the decisions, their costs and what was deferred to which phase. Two reviews by Fable 5.2, of the design and of the evidence, approved it after fixes, which were made before merging.

- [x] Decision records: [errors](docs/decisions/phase-3-errors.md), [memory](docs/decisions/phase-3-memory.md), [types](docs/decisions/phase-3-types.md), [modules](docs/decisions/phase-3-modules.md), [concurrency](docs/decisions/phase-3-concurrency.md) (designed and measured, not built)
- [x] Spec v1 in [spec/thorn.md](spec/thorn.md): 3,857 tokens; every v1 example in it runs in `tests/v1/run/spec_examples.th`
- [x] Prototypes behind `--v1`, with golden tests in `tests/v1/`; every v0 test also runs under `--v1`
- [x] Migration path: [docs/migration-v1.md](docs/migration-v1.md)
- [x] Measurements: the [syntax probe](docs/research/syntax-probe.md), [run-time cost](bench/report/phase3-runtime.md) and a [learnability pilot](bench/report/phase3-pilot.md) with Claude Haiku and Sonnet instead of the Phase 2 harness, which needs paid APIs
- [x] Review checkpoint before spec v1 is merged: both reviews approve after fixes ([verdicts and fixes](docs/decisions/phase-3.md#review)). A max-effort review that followed was stopped early: it fixed five bugs, left eight open, raised six suspicions that proved true, and did not reach large parts of the branch ([what it covered](docs/decisions/phase-3.md#a-max-effort-review-stopped-early)). [#22](https://github.com/skylarryan212-maker/Thorn/pull/22) fixed its open bugs and [#23](https://github.com/skylarryan212-maker/Thorn/pull/23) finished its checklist.

**Goal.** Decide the memory model, type system, error handling and module system that the whole roadmap can rest on, including operating systems, embedded and GPU code, without losing v0's density or safety. Write one decision record per topic in `docs/decisions/`. Each lists the alternatives, the prototypes and the measurements: token cost through the Phase 2 harness, runtime cost through the benchmarks.

Open questions, as the phase began (answered or deferred in the records):

- **Memory.** Keep "values never alias" as the default. Then decide:
  - How does code change a value in place without returning it? One option is `inout` parameters, as in Swift or Hylo.
  - How does code read a value without reference-count traffic (borrowed, read-only access)?
  - How are shared mutable structures such as graphs built: with arena indices, or explicit reference types?
  - What allocation control do real-time and embedded code get: arenas, custom allocators, a no-allocation mode?
  - Should there be an `unsafe` sublanguage with raw pointers for operating systems, hardware and C interop?
- **Types.**
  - Fixed-width integers and floats (`i8` to `u64`, `f32`).
  - An overflow policy: checked by default, with wrapping or saturating operations spelled out.
  - Interfaces for constrained generic code, and dynamic dispatch where it is needed.
  - Explicit signatures at module boundaries, with inference inside.
- **Errors.** Recoverable errors as values (result and option types) with a one-token way to propagate them; panics stay for bugs. `?` is already the conditional operator.
- **Modules.** Files as modules, imports, visibility, separate compilation and packages.
- **Concurrency.** Because values never alias, sending data between threads is safe by construction. Decide threads, channels, atomics, shared state, and async I/O for servers, with freedom from data races guaranteed.

**Deliverables:**
- the decision records
- spec v1
- prototypes behind a flag
- golden tests
- a migration path for v0 programs

Hold the **review checkpoint** before spec v1 is merged.

### Phase 4: Compiler v1, speed

The [default scorecard](bench/report/current-scorecard.md) covers all 41 benchmarks together, including Message Index, Cycle Audit and Stereo Meter. The [benchmark inventory](bench/README.md) lists the three diagnostic groups and separate application and system trials. Keep losses in the full score.

**Status:** ongoing, no longer the priority. Since 2026-12-11 Phase 5 comes first, and this phase continues as improvements listed in [#38](https://github.com/skylarryan212-maker/Thorn/issues/38), each measured against main as below.

[Borrowed split keys](docs/research/phase-4-message-index.md) cut Message Index from 53.09 to 38.28 ms on Linux/GCC vs repository Rust at 47.00 ms and C++ at 42.03 ms. Peak RSS rose 128 KiB; a buffered C++ variant still won. The other 40 programs emitted identical C. All 41 runtime medians were below stock Rust, 38 clear in the full run. Both longer repeats favored Thorn on the three close calls.

[Indexed decimal rows and private bucket appends](docs/research/phase-4-cycle-audit.md) cut Cycle Audit from 47.19 to 23.84 ms on Linux/GCC vs repository Rust at 34.19 ms. Peak RSS fell from 30,848 to 15,376 KiB; primed builds cost about 38 ms more in the full run. A separate flat-array Rust implementation still won. The other 40 programs emitted identical C.

[Streamed decimal rows and circular integer products](docs/research/phase-4-stereo-meter.md) cut Stereo Meter from 19.03 to 8.54 ms on Linux x86-64 with GCC and AVX2 vs 10.35 ms in repository Rust. Peak RSS stayed flat. Primed builds cost about 33 ms more, tiny inputs slowed down and tuned streaming Rust still won. The other 40 programs emitted identical C.

[Signed products in bounded contractions](docs/research/phase-4-contraction-products.md) cut Matrix Multiply from 31.96 to 14.30 ms on Linux x86-64 with AVX2 and GCC, versus 31.11 ms for repository Rust and 15.34 ms for Rust using the same approach. Peak RSS changed by 4 KiB, primed GCC builds cost about 18 ms more, and tiny inputs can cost more. No other suite program's GCC or Clang loaded image changed. Fixture-specific i32 Rust with native targeting remains faster.

[Adaptive private integer-pair heaps](docs/research/phase-4-pair-bins.md) cut Shortest Paths from 230.92 to 91.85 ms on Linux/GCC versus 110.44 ms for repository Rust. Peak RSS rose 256 KiB, primed GCC builds cost about 59 ms more, and some small or short-lived heaps slowed down. Other 37 GCC and Clang loaded images were unchanged. Rust using the same storage idea and its stricter queue policy still won.

[Checked delimiter scans](docs/research/phase-4-text-runs.md) cut JSON statistics from 70.899 to 35.412 ms under Linux/GCC, versus 39.105 ms for repository Rust. Peak RSS stayed flat, primed builds cost about 23 ms more, and the other 37 GCC and Clang loaded images were unchanged. Rust borrowing unescaped keys still won.

[Checked text construction and scans](docs/research/phase-4-checked-text.md) cut Expression trees from 8.652 to 6.571 ms on Linux/GCC, versus 7.137 ms for repository Rust. Peak RSS and the other 37 GCC and Clang loaded images were unchanged. Primed GCC builds cost about 20–22 ms more. Hand-tuned Rust still leads.

[Character membership](docs/research/phase-4-character-membership.md) cut Brackets from 6.311 to 4.966 ms on Linux/GCC versus 6.209 ms for repository Rust. Peak RSS stayed flat, primed builds were slightly quicker and the other 37 GCC and Clang loaded images were unchanged. Hand-tuned Rust using a byte table still won.

[Outlining recursive loops](docs/research/phase-4-recursive-loop.md) cut N-Queens from 73.397 to 68.241 ms on Linux/GCC versus 72.169 ms for repository Rust, with identical search traces. Peak RSS stayed flat, primed builds may cost a few milliseconds, and the other 37 GCC and Clang loaded images were unchanged. CPU-native builds tied Rust.

[Bounded decimal fills](docs/research/phase-4-decimal-prefix.md) cut minimum spanning forest from 43.898 to 34.425 ms on Linux/GCC versus 38.982 ms for repository Rust. Peak RSS stayed flat and higher than Rust. Primed builds improved on both affected tasks. At that checkpoint Shortest Path still trailed Rust; the other 36 GCC and Clang loaded images were unchanged. Hand-tuned Rust still leads on the forest.

[Borrowed row fields and point-map deletion](docs/research/phase-4-point-erase.md) cut LRU from 94.131 to 64.359 ms on Linux/GCC, versus 80.840 ms for repository Rust. Peak RSS fell from 19,144 to 16,896 KiB. The other 37 GCC and Clang loaded images were unchanged. Build times were noisy and a hand-tuned Rust byte scanner won.

[Checked forward minimum scans](docs/research/phase-4-minimum-scans.md) cut Edit distance from 57.923 to 29.331 ms on Linux/GCC with AVX2, versus 46.314 ms for repository Rust. Peak RSS stayed flat, primed builds cost about 18 ms more and the other 37 GCC and Clang images were unchanged. Hand-vectorized Rust won; short scalar rows slowed down slightly with Clang.

[Ordered minimum searches](docs/research/phase-4-ordered-argmin.md) cut K-means from 40.915 to 24.398 ms on Linux/GCC with AVX2, versus 32.557 ms for repository Rust. Peak RSS stayed flat. Primed builds cost about 47 ms more; the other 37 GCC and Clang images were unchanged. Hand-vectorized Rust beat GCC and tied Clang.

[Checked first-visit batches](docs/research/phase-4-filtered-scatter.md) cut Maze from 61.033 to 30.890 ms on Linux/GCC, versus 46.413 ms for repository Rust. Peak RSS stayed flat, primed builds cost about 17 ms more and the other 37 GCC and Clang images were unchanged. Hand-tuned Rust and stock Rust on open grids still won.

[Checked ASCII fallback transitions](docs/research/phase-4-fallback-scans.md) cut Pattern count from 124.46 to 24.67 ms on Linux/GCC, versus 92.73 ms for repository Rust. Other suite images were unchanged. A hand-cached Rust control tied, primed builds cost ~31 ms more and a sparse alternate input regressed ~7%.

[Checked word ID replay and string heap prefixes](docs/research/phase-4-word-ids.md) cut Install order from 79.210 to 52.693 ms on Linux/GCC, versus Rust at 60.453 ms. Peak RSS fell from 16,570 to 14,924 KiB and primed builds from 331 to 281 ms. The other 37 GCC and Clang images were unchanged. Rust with hand-cached prefixes and IDs still won.

[Bounded carries for integer sequences](docs/research/phase-4-checked-carries.md) cut Big numbers from 96.033 to 55.824 ms on Linux/GCC, versus Rust at 68.876 ms. Peak program RSS stayed at 640 KiB; primed builds cost about 26 ms more here. The other 37 GCC benchmark images were unchanged. Hand-specialized Rust controls remained faster.

[Borrowed line scans and compact rows](docs/research/phase-4-compact-rows.md) cut Trie from 13.103 to 7.980 ms on Linux/GCC, versus Rust at 9.038 ms. Peak RSS fell from 9,728 to 4,480 KiB, but primed builds took about 49 ms longer. The other 37 GCC images were unchanged. Rust still led on three alternate input distributions.

[Checked pairwise reductions](docs/research/phase-4-pairwise.md) cut N-body from 12.962 to 8.100 ms on Linux x86-64 with GCC and AVX, versus Rust at 8.733 ms. Peak memory stayed flat; primed builds cost about 50 ms more on this program. The other 37 GCC benchmark images and the Clang N-body image were unchanged.

[Private input word lists](docs/research/phase-4-input-word-lists.md) cut Spiral from 5.640 to 2.299 ms on Linux/GCC (Rust 3.310 ms); a separate same-traversal control took 2.378 ms vs Rust 3.342 ms. The primed build took about 6 ms longer on the official program. The other 37 generated programs were unchanged.

[Checked private integer stacks](docs/research/phase-4-private-stacks.md) cut Stack Machine runtime from 138.0 to 62.5 ms on Linux/GCC, versus Rust at 66.5 ms. The same program took about 12 ms longer to build with a primed runtime; Linux/Clang still trailed Rust. The other 37 GCC benchmark images were unchanged.

**Goal.** Match the speed of C++ and Rust on the benchmark set when the algorithms are the same, with competitive memory use and no loss of safety. The proposed target is a geometric mean of at least 0.9× the faster of the two. The owner's working milestone, at or below C++ in both time and peak memory on 12 of the 22 tasks, is [reached](bench/report/phase4-cpp-parity.md). The next, the same against Rust, stands at 11 of 22 ([report](bench/report/phase4-rust-parity.md)). Against the target above, the Phase 1 tasks run at 0.75× (main before that work 0.64×), and all 28 tasks at 0.70×.

- [x] **Architecture review of the current whole-program path**, covering:
  - [Design review, alternatives and matched workload controls](docs/decisions/phase-4-architecture.md) for #24. The [independent review](docs/decisions/phase-4-architecture-review.md) keeps C and whole-program checking. It does not approve separate compilation.
  - an optimizing middle-level IR between the typed IR and the backends (control-flow graph, SSA)
  - which backends: C stays for portability; evaluate LLVM and Cranelift, which would add dependencies
  - fast debug builds, incremental and parallel compilation, and programs of several files
  - separate compilation, which must settle what Phase 3 left whole-program ([deferred](docs/decisions/phase-3.md#deferred-and-to-which-phase))
- [ ] **Measure more.**
  - Add peak memory and compile time to `bench/measure.py`. Both are measured by [bench/scorecard](bench/scorecard/src/main.rs) instead: `measure.py` starts its children with vfork, so their peak would include Python's pages. Build time is the median wall time of fresh builds of each benchmark program.
  - [x] Larger, more varied tasks: sixteen in [bench/tasks-phase4](bench/tasks-phase4/README.md), with inputs generated from fixed seeds.
  - [x] Check those large inputs in CI: the golden test generates them from the same code as `gen-inputs` ([#35](https://github.com/skylarryan212-maker/Thorn/pull/35)), so the workflow did not change.
  - [Three matched controls](docs/decisions/phase-4-architecture-review.md#what-the-three-workloads-actually-measure) for Spiral, Shortest Path and Log Analyzer are profiled separately. Add others where solutions differ.
  - Profile every slow task before optimizing it.
- [ ] **Optimize, guided by the profiles.** A first pass inside the C backend is [done](bench/report/phase4-cpp-parity.md#what-changed): size classes for small blocks, string pieces without lists, streamed stdin, narrow int tables, guarded loops (bounds checks removed from proven loops) and fast paths for characters. A [second pass](bench/report/phase4-rust-parity.md#what-changed) added short-string comparison and hashing, first-k sorts, split unpacking, slices walked in place, integer `match` as a `switch`, folded lists and exact fast float parsing. A [third](bench/report/phase4-build-time.md#what-changed) compiles programs against the runtime compiled once, splits large programs in two files compiled in parallel, unrolls small constant loops, hands a once-read input over and loops over number literals without a list. A [fourth](bench/report/phase4-run-time.md#what-changed) versions loops over several lists with affine indexes and steps of either sign, reads compared ASCII characters as bytes, carries recurrences in a variable, reads `s.split.map{int(_)}` in one pass and reads once-assigned top-level numbers as constants. Candidates:
  - **Bounded integer contractions:** a closed loop filling a fresh zero row can vectorize its inner multiply-add when a read-only rectangular-prefix scan proves every result and intermediate sum fits. Ragged shapes, small grids, and uncertain arithmetic keep the original checked loop and diagnostic order. Optimized Linux x86-64 GCC/Clang builds can use AVX2 when both factors also fit a signed 32-bit magnitude bound; storage, products and sums stay 64-bit. Use `-DTHORN_NO_CONTRACTION_AVX2` for a control.
  - **Packed private integer-pair heaps:** locals observed only by heap operations, length, and truthiness can store one ordered word per entry, widening to the ordinary heap on the first out-of-range key. After 512 pops at a size of at least 16,384, clustered keys can switch to buckets with counted ties. Incompatible or sparse pushes restore the packed heap first. Escaping lists retain the ordinary representation.
  - **Closed fixed-prefix splits:** a one-byte literal split with private fixed-field reads and a same-delimiter suffix join can avoid constructing a list. The compiler retains the input snapshot and checks a missing field where the original read occurs.
  - **Closed Boolean mask folds:** a folded length and sum of checked, zero-based, unit-step indices selected through a retained immutable Boolean mask can count and sum by machine word after checking representation and bounds. A mask below 16,384 flags, an unproved range, or an unsupported representation keeps the original checked fold. On two quiet Windows runs of the frozen 22-task corpus at `6fbf923`, large Primes took 17.9% less time than stock Thorn and 19–22% less than unchanged optimized Rust and C++; only Primes emitted different C. Native cutover and fallback controls did not show a meaningful slowdown.
  - [Checked text, JSON and compact collection paths](docs/research/phase-4-checked-paths.md): lower runtime and peak application memory across the 38-task suite versus #76, with cold-build and task-specific tradeoffs. Keep removal-heavy maps on generic storage and measure concurrent Pitwall separately.
  - reference-count elision and in-place reuse, as in Koka's Perceus
  - uniqueness inference to drop copy-on-write checks
  - bounds-check elimination and inlining
  - unboxed records and tuples, string views or a character type, faster hash maps
  - zeroing only the temporaries that need it, without taking their address (Phase 3's `results_deep`)
  - string views, so pieces of the input are not copied, and reusing a list rebuilt every iteration: most of the remaining gaps to Rust ([causes](bench/report/phase4-rust-parity.md#where-thorn-trails-rust-and-why))
  - shorter builds: done in part (a precompiled runtime, two files in parallel and bounded Unix cache storage)
  - guarded loops that only read lists, or that hold a loop bounded at run time or a `push` (kmeans, bigint's `add`)
  - streaming `l=stdin.lines` read as a header and one loop, and narrow `[int]` lists (lru, primality, trie)

  - guarded rolling sums for checked rectangular integer neighborhoods; the original walk remains for unproved shapes or ranges. On the Windows Phase 1 suite, only Life emitted different C: its large fixture took about half the time, and the all-22 elapsed-time geometric mean fell about 3%. This does not replace the published cross-language report.

  - **Repeated binary stencils:** a closed unit-range loop with a proven binary radius-one update reuses two padded byte grids. The existing checked path still handles nonbinary, shared or irregular grids, and small sizes. Range evaluation and the final loop variable keep their ordinary behavior.
  - **Rectangular row views:** closed row-draining loops keep one rectangular backing and rotate it with signed axes. Ragged inputs keep ordinary lowering; appended values stay owned. Build emitted C with `-DTHORN_NO_RECT_VIEW` for the paired diagnostic control.

  - **Bounded ASCII equal-run scans:** a closed string loop that advances one local index while bytes match a fixed indexed byte can use direct reads when the string is already known ASCII and both starting indexes are valid. Small, unknown, non-ASCII and questionable bounds retain ordinary checked lowering. On two quiet Windows sessions at baseline `6fbf923`, large RLE took 21.0–21.2% less time; only RLE emitted different C among 38 programs in both language modes. Eight focused shapes confirmed no meaningful regression, but the Unicode fallback still trails a separately matched optimized Rust implementation.

  - **Bounded Unicode loop cursors:** a bounded typed proof permits long, known-valid non-ASCII string loops over a retained immutable local source to use checked cursor reads and slices. Unproved scans retain ordinary lowering. For eligible scans with a two-bound slice, the ordinary arm now hoists the source length and uses direct checked byte reads only for verified ASCII. Short non-ASCII and malformed strings retain ordinary accessors. On two quiet Windows fresh-input sessions at baseline `6fbf923`, the 4,096-scalar RLE case took about 55% less time and the expression tokenizer about 68% less time than stock Thorn. These are fresh-input gains; the original frozen ASCII suite showed no repeatable meaningful regression. The compiler proof aborts after 192 visited nodes or on the first unsupported node.

  - **Closed filtered character mirror checks:** for a private character list used only by equality with its reverse, an ASCII-only runtime guard can compare matching bytes from both ends without constructing the filtered list. Non-ASCII and other uses keep ordinary lowering.

  - **Short ASCII sort-and-join keys:** a function whose entire result is a borrowed string parameter’s `chars.sort.join` (empty separator) can sort a fresh byte copy for known ASCII lengths 1–16. Longer, unknown and non-ASCII strings retain ordinary lowering. Use `-DTHORN_NO_ASCII_SORT_JOIN` for the control.
  - **Closed ASCII character maps:** a private, pure one-byte character map can translate an owned ASCII input suffix without constructing row strings or mapped lists. Checked prefix reads stay ordinary, the writer preserves stdout flush boundaries, and non-ASCII, small, or rejected input keeps checked lowering. On the unchanged frozen Windows corpus at `6fbf923`, Caesar took 55.2–55.4% less time than stock Thorn over two 32-pair sessions; the 22-task geometric mean took 2.7–4.7% less time. Nine focused native inputs passed the +3% no-regression bound in both sessions. Thorn still takes 3.5–3.8% longer than a separately matched Rust implementation on frozen Caesar.

  - **Closed append-only integer group summaries:** a private, standalone string-key map populated only by appending integers can retain each group's length and first checked-sum failure when a single eager items projection reads only length and sum. The entries stay in ordinary insertion order; the overflow is still reported at the original sum. Maps that escape or have any other observation keep the ordinary list representation.

  Phase 1 suspects: character-by-character string work (05, 09), word splitting and maps (13, 15), and the heap of tuples in Dijkstra (20).
- [ ] **Report** speed, memory and compile time against the Phase 1 numbers, on one idle machine. Speed and memory against main, C++ and Rust on one machine: [phase4-cpp-parity.md](bench/report/phase4-cpp-parity.md); against Rust on 28 tasks, with build times: [phase4-rust-parity.md](bench/report/phase4-rust-parity.md); build times on 38 tasks: [phase4-build-time.md](bench/report/phase4-build-time.md); run time on 38 tasks, after the fourth pass: [phase4-run-time.md](bench/report/phase4-run-time.md). The Phase 1 timings came from another machine, so they are not compared.

### Phase 5: Usable for real software

**Status:** Complete. [#54](https://github.com/skylarryan212-maker/Thorn/pull/54) merged at `dfc2f97` after independent review and passing Linux, Windows, macOS, and evaluation checks.
See [projects](docs/projects.md), [decisions](docs/decisions/phase-5.md), and the measured [laps](examples/laps) and [Pitwall](examples/pitwall) examples. Source dependencies are local and pinned, C interop is app-only, and networking is synchronous HTTP. This is the Phase 5 scope, not a release or the Phase 6 evaluation.

- [x] A standard library written in Thorn: collections, strings and Unicode, files and paths, processes, time, JSON, networking (HTTP client and server) and math.
- [x] C interop via an [explicit bridge](docs/projects.md#native-c-bridge).
- [x] Tooling:
  - `thorn new`, `build`, `test` and `fmt`
  - a project manifest and a package manager
  - a formatter that prints the canonical, token-minimal style
  - machine-readable (JSON) diagnostics for agents
  - a language server
- [x] A Thorn CLI and HTTP service built and measured against equivalent workloads in other languages.
- [x] Phase 5 closeout approved; flagship examples, independent implementation review, and native platform CI recorded in [#54](https://github.com/skylarryan212-maker/Thorn/pull/54).

### Phase 6: AI learnability at scale

**Status:** First study independently checked; broader work open. Claude Sonnet 5.5 and Haiku 5.5, as Claude Code agents, grew two projects in Thorn, Rust and Python over one session each, and 160 of 161 milestones were accepted: [report](bench/report/phase6-long-sessions.md), [protocol and data](eval/phase6/README.md). The [public evidence review](bench/report/phase6-long-sessions.md#independent-review-of-the-public-evidence) is scoped to [#91](https://github.com/skylarryan212-maker/Thorn/pull/91). See [tracker #56](https://github.com/skylarryan212-maker/Thorn/issues/56) and [#12](https://github.com/skylarryan212-maker/Thorn/issues/12). [Compiler queries #57](https://github.com/skylarryan212-maker/Thorn/issues/57) and [semantic rename #58](https://github.com/skylarryan212-maker/Thorn/issues/58) are optional experiments; do not delay or change the baseline study to include them.

- [x] [Run matched long, tool-using project sessions](https://github.com/skylarryan212-maker/Thorn/issues/12): build, debug, extend, and refactor. Measure cumulative native tokens per accepted milestone, including tool reads and output, tests, failures, and retries. Done for two small projects ([report](bench/report/phase6-long-sessions.md)); larger projects, JavaScript and C++ remain.
- [ ] Add more models, and account for prompt caching and long sessions. Two Claude models are measured, with the cache split and cost; other model families are not.
- [ ] Find ways for models to learn Thorn more cheaply than reading the spec every session, such as fine-tuning open models on Thorn code. On laps, the short-reference group passed every milestone and used 11% fewer tokens in this small sample.
- [ ] Hold the **review checkpoint** on the final learnability results: the claim the project rests on. The scoped [#91](https://github.com/skylarryan212-maker/Thorn/pull/91) review does not close this gate.

### Phase 7 and later: capability milestones

See the [capability roadmap](docs/roadmap.md) for Phases 7–24 and the [62-idea placement index](docs/idea-catalogue.md) for issue ownership. The [next roadmap](docs/roadmap-13-24.md) tracks the Phase 13 trial under #85/#88. Phases 14, 15 and 16 merged in #89, #92 and #105. The [Phase 17 service candidate](examples/paddock) is under #106; an independent human operator must deploy and roll back before completion ([#114](https://github.com/skylarryan212-maker/Thorn/issues/114)). See [service review](docs/decisions/phase-17.md) for #69. The [Phase 18 dashboard](examples/relay) has an installed preview under #120. [Phase 19](docs/decisions/phase-19.md) has opt-in tools; the matched agent trial is open. [Phase 20](docs/decisions/phase-20.md) has an opt-in edit loop and dev build with measured limits. [Phase 21](docs/decisions/phase-21.md) adds typed numerical workers and an OpenCL example; Phases 22–24 remain planned. Each phase unlocks something people can build, shows it in a flagship, and states how to verify it. The later order is revisable. Phase 6 and ongoing performance work remain separate; don't treat this plan as an assignment or an implementation receipt.

| Phase | Capability |
| --- | --- |
| 7. Concurrent services | [Structured tasks](docs/tasks.md), [concurrent Pitwall](examples/pitwall_pool) and [deployment evidence](docs/decisions/phase-7.md). |
| 8. Applications and distribution | [Desktop and browser apps](examples/lap_viewer) with [pinned dependencies](docs/projects.md#sharing-source-packages). |
| 9. Real-time and numerical software | [Checked kernels](docs/decisions/phase-9.md), [simulation and audio](examples/realtime). |
| 10. Accelerated compute | [OpenCL/CPU grid, typed buffers and evidence](docs/decisions/phase-10.md). |
| 11. Self-hosting | [Bootstrap from the pinned Rust seed, test stage 2, verify fixed-point builds](docs/decisions/phase-11.md). |
| 12. Constrained and freestanding targets | [Run a bounded sensor step on an emulated RISC-V board](docs/decisions/phase-12.md). |
| 13. Preview toolchain | [Verified installs, project pinning, source debugging and rollback](preview/README.md). |
| 14. Reusable libraries | [Generated C API and package-owned native adapter](docs/projects.md#native-library-v1). |
| 15. Release workspaces | [Sign, discover, resolve, inspect, update and restore releases](docs/projects.md#release-workspaces). |
| 16. Reliable data applications | [Stream, index and recover an offline telemetry catalogue](docs/decisions/phase-16.md). |
| 17. Deployable web service | [Operate a multi-user telemetry service](examples/paddock) with [bounded streaming and request-local storage](docs/tasks.md#request-streams). |
| 18. Interactive applications | [Install Relay](examples/relay), edit and save settings, follow Paddock or use a recording offline. |
| 19. Agent tooling | [Inspect exact checked references and preview a rename](examples/strategy) without writing files. |
| 20. Edit and build speed | [Repeat local checks and builds](docs/decisions/phase-20.md) with opt-in reuse and a separated native dev profile. |
| 21. Numerical computing | [Run the same thermal tray pipeline](examples/heat_grid#phase-21-batched-thermal-trays) on serial CPU, typed workers or an explicit OpenCL session. |

- [x] Explicit task ownership, bounded queues, checked worker effects, cooperative cancellation and shutdown.
- [x] Demonstrate multiple clients, overload, error handling, deadlines, drain and verified nginx TLS on loopback; [record throughput, tail latency and memory](docs/decisions/phase-7.md).
- [x] Independently [review the worker boundary and correct bootstrap capture handling](docs/decisions/phase-17.md#independent-review) for #69.
- [ ] Confirm the native CI matrix and bootstrap checks on the corrected Phase 17 revision before release.
- [ ] Obtain a human deployment and rollback report from an independent operator for [Paddock](examples/paddock). Automated rehearsals do not count.
- [x] Build and distribute the same [lap viewer](examples/lap_viewer) for desktop and browser, restore pinned sources offline and [independently check the result](docs/decisions/phase-8.md#independent-review).
- [x] [Check installed dashboards](docs/decisions/phase-18.md#acceptance-evidence) on Windows/Tk and Chromium, including saved data migration and a local Paddock restart.
- [x] Verify [snapshot identity, bindings, refusal cases and in-memory rename](docs/decisions/phase-19.md) with the matched offline maintenance replay.
- [ ] Compare agent sessions with and without Phase 19 tools before recommending a default. This does not close [#12](https://github.com/skylarryan212-maker/Thorn/issues/12), [#56](https://github.com/skylarryan212-maker/Thorn/issues/56), or [#93](https://github.com/skylarryan212-maker/Thorn/issues/93).
- [x] Run a two-dimensional [heat grid](examples/heat_grid) on GPU and CPU; [verify ownership, output, transfers, fallback and crossover](docs/decisions/phase-10.md#independent-review).
- [x] Use the [opt-in Linux bootstrap](bootstrap/README.md) to compile the compiler, reproduce the output and test stage 2. Keep the Rust compiler as the default.
- [x] [Compile and run a sensor filter](examples/sensor) on emulated RV64IM, with checked faults, stack measurements, no heap and explicit capacity limits.
- [x] Build and test [a static Thorn library](docs/decisions/phase-14.md) from independent C and C++ consumers. Run `cargo test --locked --test native_library` on each supported native platform before sign-off.
- [x] Exercise [signed dependency updates](examples/workspaces) across two local repositories with an HTTPS origin, clean offline consumers and rollback. Use `cargo test --locked --test release_workspaces` on Linux. Verify independent review and CI on the actual candidate before merge.

## Ideas to test, not decisions

- **Closer to Jelly's density:** tacit (point-free) chains, implicit arguments beyond `_`, vectorized arithmetic on lists, short aliases for common builtins. Adopt only what the Phase 2 harness shows models use correctly.
- **Numeric code**, where n-body loses to minified Python: vector or array arithmetic, shorter field access.
- **Claude's token counts**, from the token-counting API once a key is available.
- **A smaller spec to read:** a core spec, plus sections a model reads only when a task needs them. Most tasks use one or two v1 features ([Phase 3](docs/decisions/phase-3.md#the-main-open-risk-the-spec)).
- **One canonical, token-minimal layout** enforced by a formatter, so models and tools agree.

## Commands

```sh
cargo build --release
cargo run --release -- run examples/squares.th     # also: build, check, emit-c
cargo run --release -- run --v1 prog.th            # Thorn v1
THORN_WHOLE=1 cargo run --release -- run prog.th   # one C file, without the precompiled runtime
cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test --workspace
python examples/lap_viewer/tools/package_test.py   # repeatable desktop/web ZIPs with fixed inputs (stdlib only)
THORN_CC="gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all" ASAN_OPTIONS=detect_leaks=0 \
  cargo test --release --test golden               # the golden suite under ASan and UBSan; clang takes the same flags
THORN_CC="gcc -fsanitize=undefined,float-cast-overflow -fno-sanitize-recover=all" \
  cargo test --release --test golden               # UBSan alone, which keeps the size-class allocator

# Benchmarks, in a Python virtual environment:
python -m pip install -r bench/requirements.txt
python bench/prepare_large.py                      # restore Phase 1 and prepare tasks 39–41
# Or restore offline from a separate checkout with prepared Phase 1 outputs:
# python bench/prepare_large.py --from-worktree ../prepared-thorn
python bench/test_harness.py WorktreeFixtures      # focused offline checks (stdlib only)
cargo build --release -p thorn -p thorn-scorecard
cargo run --release -p thorn-scorecard --bin gen-inputs   # write the Phase 4 tasks' large inputs
nice -n 10 target/release/scorecard --pin 4 --rounds 11 --build-rounds 3 --json scorecard.json
                                                   # idle machine: time, peak memory and build time against
                                                   # C++ and Rust, all 41 by default; --suite selects a subset
python bench/run.py check --phase1 -l th --large            # Thorn against historical Phase 1 fixtures
python bench/test_harness.py
python bench/tokens/report.py --check              # the token report still matches the sources
python bench/run.py check --phase1 -l jelly --large         # slow; exits nonzero when a fixture times out
python bench/measure.py --phase1 --rounds 7 --output bench/.work/local-timings.json   # idle machine only
python bench/compare.py --baseline OTHER/target/release/thorn   # another compiler, and v0 against v1
python bench/compare.py --rc-variants              # plain, atomic and Lean-style reference counts
python eval/phase3/summarize.py                    # the Phase 3 pilot's tables
python eval/phase6/tables.py eval/phase6/results/laps.json --project laps    # the Phase 6 tables (also budget)
python eval/phase6/verify.py                       # cross-check the public usage and grades offline
python eval/phase6/regrade.py                      # grade every published Phase 6 snapshot again
```

Thorn needs a C compiler: `clang` or `gcc` on PATH, or `python -m ziglang cc` from the benchmark requirements. `THORN_CC` picks one explicitly, and on Unix `THORN_CACHE` selects the parent of the private build cache. Windows builds use private temporary workspaces.

### Replaying the property tests

[Issue #59](https://github.com/skylarryan212-maker/Thorn/issues/59) adds four
hosted families alongside `bench/guardfuzz`. Run them with
`cargo test --locked -p thorn --test signed_divmod --test map_order --test unicode_slice --test nested_snapshot -- --nocapture`
or the usual workspace suite. All use the normal Thorn CLI and C toolchain
with seeds 23, 59 and 20261213.

- [Signed arithmetic](compiler/tests/signed_divmod.rs) compares `//` and `%`
  against a widened integer model. Divisors are nonzero and the
  unrepresentable quotient `i64::MIN // -1` is excluded.
- [Map order](compiler/tests/map_order.rs) updates a key, saves a copy,
  then removes and reinserts the key. Its position must be last in the
  changed map and unchanged in the copy. Inputs are map size (1–257)
  and the key's original zero-based position.
- [Unicode slicing](compiler/tests/unicode_slice.rs) checks two signed bounds on
  a six-scalar string with all four UTF-8 widths and a combining mark. The
  Rust `chars()` model counts negative bounds from the end and selects only
  existing positions in `[lo,hi)`, clipping out-of-range bounds and leaving
  reversed slices empty. Two integers encode the selected scalars exactly,
  three per column at most. Each seed replays all 225 bound pairs in −7…7
  plus 64 cases with a wider bound (up to ±4096).
- [Nested snapshot](compiler/tests/nested_snapshot.rs) stores one list under
  two keys, copies the map, then replaces a single list element. A flat array
  checks all four cells of both maps. Each seed reorders the 1,012 valid
  combinations of index (0–3) and replacement byte (3–255).

The [shared reducer](compiler/tests/pair_cases/mod.rs) tries a single row
and smaller valid inputs. A wrong answer must reproduce with the same
error direction in each output column. If removing other rows loses
the failure, it keeps the original batch. Review the temporary `.th`,
`.in` and model-generated `.out` files before copying them to `tests/run/`.
Build, process and I/O failures fail separately and are not reduced.
The truncation, key-position, dropped-mark and shared-write controls inject
mock responses only.
