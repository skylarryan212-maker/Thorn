# Phase 11: a standalone, reproducibly self-built Thorn compiler

**Decision:** keep the existing Rust compiler as the default optimizing
compiler and bootstrap seed. Add a separate [opt-in compiler](../../bootstrap)
for Linux x86-64. No changes to the normal compiler's optimization passes,
code generation, default behavior, dependencies or test expectations.

## What builds what

1. Read the pinned Rust implementation at
   [44db0cad](https://github.com/skylarryan212-maker/Thorn/commit/44db0cad69d8bd93c3675da7c653ea6d1d56bbd2).
   Use `cargo build --offline --locked` and invoke this compiler once to build
   a runnable Thorn source-to-C driver (stage 0).
2. That driver reads the actual Thorn compiler source and emits the C for
   the first independent compiler. GCC compiles the result with its C host,
   the value runtime and the ordinary checked runtime (stage 1).
3. Stage 1 runs `emit-c --v1 bootstrap/engine.th` over the same source to
   build stage 2. Stage 2 repeats this for stage 3. Both generated C and
   entire linked executables must match **byte for byte** between adjacent
   stages, not just agree on their own version string. The stage PATH contains
   only GCC, the assembler and linker. No stage after 0 links a Rust
   frontend, invokes another compiler for Thorn, or reads a pre-generated AST.
4. Exercise stage 2 as the compiler under test. In another directory, make a
   controlled change to integer emission in the Thorn source, rebuild it
   using stage 2, then observe the marker in the modified compiler's output,
   and its absence in the original compiler. This checks that we did not
   merely copy an old compiler through the stages.

The Thorn code owns tokenization, parsing, the typed graph (integer handles
into an arena with type and operation fields), inference, effect checks,
diagnostic decisions, C emission, project/package planning and editor
requests. The host C handles process/file I/O and tool invocation. Generated
programs retain runtime helpers including tagged values, checked arithmetic,
ownership, allocation, task support and the C bridge. Python orchestrates
builds and verification. Rust is still required to start from the seed and
to build the existing test harnesses, not to run the result or construct the
next stage. This is **not** an all-Thorn OS, linker or runtime.

## Behavior gate

Linux x86-64, GCC 14.2.0, Rust 1.92.0, Python 3.12.16, Zig 0.17.1, Node
24.24.0. Reproduction instructions: [bootstrap/README](../../bootstrap/README.md).
Checked against the pinned source with the offline archive option. Stages
1, 2 and 3 all produced these same local SHA-256 values:

```text
C    8112cdaa4a84f31fdf41841a7d3e5be5ec54e2fe544d074c947f55b8b4fe592f
CLI  22f7f7739e40b2a21c5ad4c8283a8b19750582fe7b9d453a429facbc80e74b19
```

These are **within-toolchain** identities, not a promise that another system
linker or GCC will emit identical machine code. The default Git path reads
the pinned tree with `git archive` and doesn't check out or edit the seed.

- The unchanged `diagnostic_cli` (10), `output_cli` (1), `projects` (26 plus
  the normally ignored Zig/Node run) and `no_alloc` (3) tests pass.
  Project execution uses the stage-2 binary directly. Tests whose Rust
  interface normally calls the compiler library use a test-only
  [adapter](../../bootstrap/test_adapter.rs) to run stage 2 and compile the
  emitted C, not the ordinary Rust implementation. The same adapter directs
  the unchanged **647-case golden** harness to this compiler, including v0
  and v1, runtime and compile errors, benchmarks and debug allocator cases.
- Check each of 549 non-bootstrap `.th` sources under `tests`, `examples`,
  `bench`, `compiler`, `docs` and `eval` as standalone v1 inputs. Both compilers
  accepted 374 and rejected 175. All 175 rejection JSON objects matched,
  including position and message; some are modules, not intentionally
  invalid files. This is not a claim of identical human-readable output.
  Compare 272 runnable fixtures separately (157 run, 73 panic, 3 exit,
  38 benchmarks and one example). These checks overlap the golden suite;
  don't add the numbers as independent examples.
- [Extra controls](../../bootstrap/semantics.py) compare 46 focused primary
  diagnostics and exercise semantics beyond the repository corpus. The Rust
  compiler used as a comparison oracle does not participate in stage-2
  compilation. Internal Rust optimizer and cache tests remain on the normal
  compiler; they aren't tests of this backend.
- Additional controls exercise map and set growth after removal, checked
  unsigned-to-signed conversion, predicate truthiness, compound updates,
  typed helpers that may never be called, and a fresh project. A passing
  test file cannot hide an invalid application or an empty suite.

## Cost of the baseline

One local x86-64 Linux run on an AMD EPYC 9V74, pinned to one logical CPU.
Six alternating pairs, median elapsed time and median Linux peak RSS
(KiB), using a small native `wait4` launcher. Rust is the release compiler;
the independent compiler is the GCC `-O1` build above. The scanner-only
comparison uses Rust `-O` and GCC `-O3` harnesses. This compares
**compiler implementations**, not application runtime. Timing noise and
different optimization levels preclude any general language-speed claim.

| Operation | Rust ms | Thorn ms | Rust KiB | Thorn KiB |
| --- | ---: | ---: | ---: | ---: |
| Scan 195 files | 1.92 | 8.87 | 1,332 | 4,224 |
| Check N-body | 1.71 | 5.68 | 2,864 | 3,324 |
| Check the compiler | 65.91 | 637.21 | 20,092 | 59,592 |

The scanner compares all 45,707 coarse token classes and byte spans before
timing. Each scanner process takes the median of 11 complete in-memory passes;
loading and constructing the inputs are excluded from that timer but count
towards peak memory. The two `check --v1` rows include process startup and
file reads. Run [measure.py](../../bootstrap/measure.py) to see all pairs.
The much larger tagged values and general collections are a reason to
profile this implementation further, not a measured attribution. Do not
replace the default compiler on the basis of self-compilation alone.

The tested support boundary is the documented Linux host and these behavior
suites. Equality on this corpus is not proof of complete language equivalence
or production readiness. Future changes should extend differential checks,
especially for recursive inference, unusual control flow and CLI errors.

### Known differences outside these suites

The standalone checker can conservatively settle a global's numeric type
after an indirect read, even if that call's result was discarded. For example:

```text
x=0
f()=x
f()
x+=0.5
print(f())
```

The regular compiler prints `0.5`; this checker rejects the later float
write. Starting with `x=0.0` or `x:float=0` prints `0.5` with both. It
would be incorrect to widen every global retroactively: replacing the
getter with `f()=print(x)` makes the original value observable, and then
both reject the implicit change. Wider inference needs to propagate
constraints through calls, not just change stored bytes.

Outside the corpus, rejected programs can have different type wording,
source spans and hints. Non-`check` commands may exit 101 on a compiler
diagnostic rather than the regular CLI's 1. Prefer structured `check`
when integrating the compiler. The optional, unoptimized sanitizer build
also needs more stack than the regular build for self-compilation.
