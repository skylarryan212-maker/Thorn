# Repeat edits and builds locally

In a native project, run `thorn session` and leave it open. Save a change
and type `check`; type `build` or `test` when you want one of those
actions. Type `quit` to leave. No files are watched or executed until you
ask. It reads saved files, verifies pins and performs a complete check after
every edit. In this session, tests get an empty stdin rather than the session's
command stream.

Use `thorn session --dev` or a one-shot `thorn build --dev` when the C
optimization time is getting in the way of edits. Dev executables and C
libraries go under `target/dev-build`, not over the default build. For a
standalone file, use `thorn build --dev FILE.th -o OUT` to name a distinct
output. `thorn run --dev FILE.th` compiles in scratch and runs without
publishing an executable. Dev native
binaries are for local iteration, not deployment. Continue using the normal
build for final verification. A dev no-op can be slower than an eligible
default build that already has an exact executable cached.

`thorn session --fresh` repeats all lexing too. Compare with this rather
than attributing process startup or OS file caching to the lexical cache.
The session reports each command's success and its cumulative lexical hits,
misses and retained storage. Program/test output can appear before a result
line. The command exits normally on `quit` even if an earlier request failed.

## Reproduce

From the repository root with the pinned local compiler:

```sh
cargo +1.92.0 build --locked --release -p thorn
python examples/edit_loop/verify.py --thorn target/release/thorn
python examples/edit_loop/measure.py --thorn target/release/thorn --out edit-loop.json
```

On Windows add `.exe` to the compiler path. The measurement script uses
Python 3 and psutil; neither is required by the Thorn commands. The replay
uses disposable sources and loopback only. It edits the implementation and
then the public interface of a service with two pinned source packages. It
also verifies changed C headers and flags, invalid edits, profile isolation,
and exact parser/type diagnostics against the normal CLI.

See the [Phase 20 decision and measurement](../../docs/decisions/phase-20.md)
for trade-offs and reproduction limits.
