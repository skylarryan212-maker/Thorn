# Phase 20: a faster local edit loop without changing the build you ship

[Try the edit loop](../../examples/edit_loop) · [Phase 20 claim](https://github.com/skylarryan212-maker/Thorn/issues/124) · [Architecture baseline](phase-4-architecture-review.md) · [Development profile proposal #67](https://github.com/skylarryan212-maker/Thorn/issues/67)

## Keep the clean build authoritative

- **Opt-in resident session.** Type `check`, `build`, or `test` after saving changes. Each request reloads the manifest, source graph and verified dependencies. It may reuse tokens for exactly identical files, rebased to their location in the newly assembled project. Unchanged source after an earlier file moves can still hit. The parser, import resolver and whole-program checker rerun, including generic specialization, global/effect checks and diagnostics. A syntax error is never a successful check or a reusable native result.
- **Bounded, in-memory only.** The token cache retains at most 64 inputs and 2 MiB of accounted source/token storage, not 2 MiB total process RAM. A file over 128 KiB is not retained. Compare entire normalized bytes, with no file timestamp or digest serving as proof. Lexing is edition-independent; programs are always parsed and checked in their actual selected mode. No files or cache entries survive the process. `--fresh` disables token reuse for a same-process control.
- **Separate native dev profile.** `thorn build --dev`, `thorn run --dev`, `test --dev` and `thorn session --dev` use the same checked C lowering, with `-O0 -g -fno-omit-frame-pointer` instead of the normal optimization path. Dev builds compile the full C program, runtime, and any host or native bridge in a fresh workspace. They neither consume nor publish release runtime objects or executable cache entries. Projects publish into `target/dev`; a dev build of a standalone file uses `.dev` before the platform executable suffix unless you provide `-o`. Check operations do not require a C compiler. The default, browser and embedded/freestanding targets are unchanged. The native profile intentionally does not change workspace, release or web packaging.

This is not cached type inference, per-module native compilation, live editing or a new backend. Keep the current C/whole-program reference and the existing checkpoint before any separate-compilation adoption.

## Native reuse and profiling decisions

Do **not** add native result reuse. The replay changes a header included by the C bridge without changing Thorn sources and obtains a different response; it also changes the compiler flags with identical source and profile. A cached syntax hit is not evidence for reusing any executable. A finer native cache still needs a verified input boundary for transitive headers, libraries, compiler/target identity, flags and all relevant search inputs. The default driver retains its existing paths.

The timing harness measures compiler request time and separately samples process-tree RAM. `-g` identifies generated C, not a verified native stack-to-Thorn line map. The separate `thorn debug` command uses checked Thorn source points and has different execution constraints. Do not advertise general application source profiling or mix its instrumented costs into this comparison; source-linked sampling of optimized code needs a separate mapping and validation pass.

## Reproducible behavior and edit workloads

- Run [the callback-free local replay](../../examples/edit_loop/verify.py) with the actual compiler. It compares 13 exact outcomes with a no-cache resident process and a one-shot clean check: Unicode/CRLF and shifted module locations, parser/type errors, changed import identity, stale and explicitly repinned transitive packages. Native cases cover changed C headers, changed compiler flags, successful native-library and standalone builds, and the same clean error with no replacement executable.
- Start the disposable service from two pinned source packages. Both clean and resident builds return reserve **7** initially, **9** after a transitive leaf edit, reject an incompatible public signature without replacing the output, then return **12** after the caller is updated. The final project tests pass. Nothing is deployed.
- The [timing harness](../../examples/edit_loop/measure.py) copies Laps, Pitwall and the native bridge unchanged for the cold/no-op cases and applies the same leaf and public API edits to both arms. It separately compares `--fresh` to token reuse on checks and `--fresh` release to `--fresh --dev` on builds. Source edits and explicit lock updates happen outside the clocks. Outputs after all measured builds are checked against equivalent results, including a real loopback Pitwall response. Pitwall's maintained source and throughput benchmarks are untouched.

## Working envelope

- A faster dev build does not make an application run faster. Check the normal optimized binary before shipping. A fast no-op based on the existing release executable cache can beat recompiling a dev build. Keep measurements by workload, host and compiler, not cross-host ratios.
- The resident session sees saved local files, not unsaved editor overlays. `test` explicitly executes local project tests with empty stdin. There are no automatic builds, edits, model runs, external services or package refreshes.
- Broader checked-result reuse, safe native dependencies and source-linked optimized profiling remain follow-ups. The decision does not change Phase 6 or the continuously tracked compiler/runtime optimizations.
