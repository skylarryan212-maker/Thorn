# Phase 20: a faster local edit loop without changing the build you ship

[Try the edit loop](../../examples/edit_loop) · [Phase 20 claim](https://github.com/skylarryan212-maker/Thorn/issues/124) · [Architecture baseline](phase-4-architecture-review.md) · [Development profile proposal #67](https://github.com/skylarryan212-maker/Thorn/issues/67)

## Keep the clean build authoritative

- **Opt-in resident session.** Type `check`, `build`, or `test` after saving changes. Each request reloads the manifest, source graph and verified dependencies. It may reuse tokens for exactly identical files, rebased to their location in the newly assembled project. Unchanged source after an earlier file moves can still hit. The parser, import resolver and whole-program checker rerun, including generic specialization, global/effect checks and diagnostics. A syntax error is never a successful check or a reusable native result.
- **Bounded, in-memory only.** The token cache retains at most 64 inputs and 2 MiB of accounted source/token storage, not 2 MiB total process RAM. A file over 128 KiB is not retained. Compare entire normalized bytes, with no file timestamp or digest serving as proof. Lexing is edition-independent; programs are always parsed and checked in their actual selected mode. The token cache writes nothing and is discarded when the session exits. `--fresh` disables token reuse for a same-process control.
- **Separate native dev profile.** `thorn build --dev`, `thorn run --dev`, `test --dev` and `thorn session --dev` use the same checked C lowering, with `-O0 -g -fno-omit-frame-pointer` instead of the normal optimization path. Dev builds compile the full C program, runtime, and any host or native bridge in a fresh workspace. They neither consume nor publish release runtime objects or executable cache entries. Projects publish into `target/dev-build`, which cannot collide with a package name. A dev build of a standalone file requires an explicit `-o OUT`; a suffix-based default could overwrite another source's release executable. Check operations do not require a C compiler. The default, browser and embedded/freestanding targets are unchanged. The native profile intentionally does not change workspace, release or web packaging.

This is not cached type inference, per-module native compilation, live editing or a new backend. Keep the current C/whole-program reference and the existing checkpoint before any separate-compilation adoption.

## Native reuse and profiling decisions

Do **not** add native result reuse. The replay changes a header included by the C bridge without changing Thorn sources and obtains a different response; it also changes the compiler flags with identical source and profile. A cached syntax hit is not evidence for reusing any executable. A finer native cache still needs a verified input boundary for transitive headers, libraries, compiler/target identity, flags and all relevant search inputs. The default driver retains its existing paths.

The timing harness measures compiler request time and separately samples process-tree RAM. `-g` identifies generated C, not a verified native stack-to-Thorn line map. The separate `thorn debug` command uses checked Thorn source points and has different execution constraints. Do not advertise general application source profiling or mix its instrumented costs into this comparison; source-linked sampling of optimized code needs a separate mapping and validation pass.

## Reproducible behavior and edit workloads

- Run [the local replay](../../examples/edit_loop/verify.py) with the actual compiler. It compares 13 exact outcomes with a no-cache resident process and a one-shot clean check: Unicode/CRLF and shifted module locations, parser/type errors, changed import identity, stale and explicitly repinned transitive packages. Native cases cover changed C headers, changed compiler flags, successful native-library and standalone builds, and the same clean error with no replacement executable.
- Start the disposable service from two pinned source packages. Both clean and resident builds return reserve **7** initially, **9** after a transitive leaf edit, reject an incompatible public signature without replacing the output, then return **12** after the caller is updated. The final project tests pass. Nothing is deployed.
- The [timing harness](../../examples/edit_loop/measure.py) copies Laps, Pitwall and the native bridge unchanged for the cold/no-op cases and applies the same leaf and public API edits to both arms. It separately compares `--fresh` to token reuse on checks and `--fresh` release to `--fresh --dev` on builds. Source edits and explicit lock updates happen outside the clocks. Outputs after all measured builds are checked against equivalent results, including a real loopback Pitwall response. Pitwall's maintained source and throughput benchmarks are untouched.
- The Windows offline workspace suite passed **192 tests**, with the optional browser test run successfully separately using Zig 0.14.1 and Node 24.11.1. Formatting and strict Clippy passed. Default compiler emission stayed byte-identical to `d17fa9c` on 118 v0, 44 v1 and 38 benchmark programs, and all 136 structured failure diagnostics matched. The narrower native edit-loop/profile replay also passed on Linux GCC.

## What the measurements show

Evidence is pinned to source fac15ae, tree 6df47ef, based on d17fa9c. [Raw Windows rows](data/phase20/windows-zig.jsonl) · [Raw Linux rows](data/phase20/linux-gcc.jsonl) · [Native runtime control](data/phase20/linux-laps-dev-runtime.json). Each JSONL begins with the source, binary and host receipt, then one row per operation. Each host ran 21 randomized same-host check blocks, five build blocks and three separate RAM blocks per action; all 192 recorded build outputs per host ran the expected workload. Time includes the session request round trip. Build memory is sampled summed process-tree RSS (2 ms polling target), not program memory or an exact peak. Cold means an empty Thorn build cache and a new session, **not** a clean machine or unprimed SDK. Short cold checks often finished before a meaningful RSS sample; their raw samples are retained but not presented as peaks.

Windows 11 x64, 32 logical CPUs, used Rust 1.92.0 and Zig 0.17.1's bundled Clang 22.1.8. Background CPU was 13.4% at the pre-run sample, so this is a paired Windows observation, not an idle-lab claim. The initial one-block pilot also saw an unprimed SDK dev cold build take about eight seconds on Laps. Linux x86-64, AMD EPYC 9V74 with nine visible CPUs, used installed Rust 1.100.1 and GCC 14.2.0, under the shared timing lock with 0.1% sampled background CPU before timing. Do not compare times across the hosts. No standalone Linux Clang or macOS timing is claimed.

The measured revision wrote dev project artifacts under `target/dev`. Review found that a valid Unix package named `dev` has a release executable at that path. The corrected profile publishes to `target/dev-build` instead; no parser, compiler option, benchmark input, or cache-hit rule changed. Both build orders are exercised in the replay. The standalone output guard is not part of the project timing table; no timing rows were replaced.

### Build, release → dev (milliseconds / sampled peak MiB)

| Host / project | Cold | No-op | Leaf | Public API |
|---|---:|---:|---:|---:|
| Windows / Zig Clang · Laps | 936→394 / 169.7→116.9 | 937→368 / 166.8→118.1 | 915→376 / 164.0→119.2 | 921→377 / 172.3→118.0 |
| Windows / Zig Clang · Pitwall | 1848→587 / 200.4→193.0 | 1702→540 / 201.2→193.7 | 1862→547 / 203.5→193.5 | 1852→652 / 202.8→194.5 |
| Windows / Zig Clang · Bridge | 385→400 / 130.1→134.1 | 371→461 / 129.4→114.6 | 379→314 / 135.1→124.6 | 378→474 / 128.3→117.8 |
| Linux / GCC · Laps | 1357→342 / 66.8→47.0 | 2.53→391 / 4.8→47.0 | 484→351 / 66.3→47.0 | 537→349 / 66.2→47.1 |
| Linux / GCC · Pitwall | 1925→582 / 83.8→58.1 | 1960→545 / 83.8→58.2 | 1907→559 / 84.0→58.7 | 1939→558 / 83.7→58.5 |
| Linux / GCC · Bridge | 217→273 / 34.3→38.1 | 219→262 / 34.4→38.1 | 208→275 / 34.4→38.1 | 210→312 / 34.4→38.2 |

Laps and Pitwall leaf and API edits got faster on both hosts; Pitwall's median leaf build went from about 1.9 s to 0.55 s. The Bridge build is not a recommendation for dev: on Linux all four modes were slower, and Windows block results were mixed. Linux Laps already hits an exact default executable on a no-op, where a dev recompile takes about 390 ms instead of 2.5 ms. Choose the profile according to the project and type of work; the compiler does not silently switch profiles.

Dev binaries were roughly 3–6× as large as the release binaries in these examples. In a separate Linux Laps control with 18,400 CSV rows and matched output, the median execution including process startup was **3.96 ms release versus 15.40 ms dev**, 11 paired runs after one warmup. To replay, build both profiles of unedited Laps; use CSV header `car,lap,ms`, then one row for each lap `l=1…2300` and car `j=0…7` with name `Car{j}` and time `71000+j+(l % 700)`. Pass the same file to each binary and shuffle their order with seed 1421. This is evidence for a tighter edit loop, not a faster program. [Decoded debug-line probe](data/phase20/source-profile-probe.txt) found generated C locations and no Thorn locations.

### Check, fresh resident process → token reuse (milliseconds / sampled peak MiB)

| Host / project | Cold | No-op | Leaf | Public API |
|---|---:|---:|---:|---:|
| Windows / Zig Clang · Laps | 9.52→9.43 / — | 1.45→1.25 / 9.4→9.8 | 1.91→1.68 / 9.6→9.9 | 2.20→2.02 / 9.6→9.9 |
| Windows / Zig Clang · Pitwall | 10→10 / — | 2.17→1.84 / 9.6→10.1 | 2.63→2.31 / 9.8→10.2 | 2.95→2.63 / 9.8→10.3 |
| Windows / Zig Clang · Bridge | 9.92→9.78 / — | 0.63→0.64 / 9.2→9.2 | 0.77→0.73 / 9.2→9.2 | 1.17→1.19 / 9.2→9.2 |
| Linux / GCC · Laps | 2.05→1.97 / — | 1.29→1.07 / 3.8→4.1 | 1.18→1.02 / 3.9→4.1 | 1.20→1.01 / 3.9→4.2 |
| Linux / GCC · Pitwall | 2.93→3.06 / — | 2.00→1.70 / 4.3→4.7 | 1.96→1.73 / 4.4→4.7 | 1.90→1.74 / 4.4→4.7 |
| Linux / GCC · Bridge | 0.90→0.90 / — | 0.25→0.24 / 3.3→3.2 | 0.27→0.28 / 3.3→3.3 | 0.27→0.27 / 3.3→3.3 |

This is a sub-millisecond improvement: Laps and Pitwall made six or seven exact token hits on a no-op and four to six on edited files. Their ordinary warm checks saved roughly 0.16–0.33 ms on these hosts and retained more RAM. Bridge had one to three hits and no reliable timing improvement. Cold checks have zero hits; no whole-program checker work is skipped. Keep the feature opt-in and `--fresh` available.

## Working envelope

- A faster dev build does not make an application run faster. Check the normal optimized binary before shipping. A fast no-op based on the existing release executable cache can beat recompiling a dev build. Keep measurements by workload, host and compiler, not cross-host ratios.
- The resident session sees saved local files, not unsaved editor overlays. `test` explicitly executes local project tests with empty stdin. There are no automatic builds, edits, model runs, external services or package refreshes.
- Broader checked-result reuse, safe native dependencies and source-linked optimized profiling remain follow-ups. Keep #67 open for broader application runtime and platform evidence before promoting the dev profile. The decision does not change Phase 6 or the continuously tracked compiler/runtime optimizations.
