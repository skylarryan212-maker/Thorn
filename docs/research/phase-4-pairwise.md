# Checked pairwise reductions: N-body

The [N-body program](../../bench/tasks/22-nbody) went from **12.962 to
8.100 ms**, versus 8.733 ms for the repository's optimized Rust program on
this Linux/GCC host. It still runs all 200,000 steps and all ten interactions
per step. The price is **about 50 ms more per fresh program build** with
the runtime already compiled. This is a win for repeated or longer runs,
not for building and running this input once. No benchmark source, input,
expected output, compiler flag or language rule changed.

## What changed

The baseline already checks list bounds and sharing once at loop entry.
Its hot code still issued scalar square roots and divides for each pair.
The [new path](../../compiler/src/codegen/pairwise.rs) batches independent
binary64 calculations across pairs, then applies each field update in the
original order. This host now executes three packed square roots and three
packed divides per step (4 + 4 + 2 pairs). It does not use approximate
reciprocals, fast math, fused multiply-adds, reassociated sums or threads.

The proof deliberately accepts a small class of loops:

- A runtime-bounded, zero-based unit loop contains a triangular traversal
  (`0 <= i < j < N`, constant N from three through six), optionally followed
  by a pointwise sweep over those records. The generator is bounded in
  size. It does not inspect filenames, variable names or physical constants.
- The existing guard must prove the live list is unshared, large enough
  and stable. Its records contain only binary64 fields. Only the first N
  records are copied into scratch storage on the stack, never the rest.
  An odd tail duplicates a valid arithmetic lane, never a field update.
- Pair-local expressions can depend only on literals, fields that the pair
  loop never writes, and locals already assigned once in that pair.
  Reductions are ordered `+=` or `-=` stores. The optional sweep remains
  scalar and in order. The final counters and temporaries are preserved.
- Only one source division is allowed. Every lane is checked for either
  signed zero before division. No other failure or observable side effect
  can intervene, so a zero still reports the original source line and
  reason. Square roots require a proof that their argument is not negative.
- Optimized Linux x86-64 GCC 12+ builds with ordinary evaluation precision
  can dispatch at runtime if the CPU supports AVX. Otherwise the original
  guarded scalar loop remains. A shared or short list takes the original
  checked path. Neither the CPU test nor a successful bounds proof alone
  enables the new path.

## Runtime, memory and builds

Baseline `562923de35ad3beb3ed79e6f31b64e46c616013c`. Implementation and
tests before this report: Git tree `6be013b47c0d487c18cf3ccbfc956f048669a56f`.
Linux x86-64, AMD EPYC 9V74, GCC 14.2 (`thorn build`, `-O2 -std=gnu11
-w -ffp-contract=off`), Rust 1.92.0 (`--edition 2021 -C opt-level=3`).
Times include process startup and I/O. Each block used a warm-up followed
by shuffled, balanced rotations of the baseline, that same executable
again, candidate and Rust. A native parent timed fork through wait4 and
recorded peak RSS. Builds ran on CPUs 5–8, timed programs on CPU 8.

| Official large input | Rounds | Before ms | After ms | Rust ms | After faster than Rust |
|---|---:|---:|---:|---:|---:|
| GCC focus | 44 | 13.516 | 8.342 | 9.116 | 37/44 |
| GCC suite | 12 | 12.471 | 8.006 | 8.520 | 12/12 |
| GCC repeat | 24 | 12.493 | 8.021 | 8.557 | 24/24 |
| **GCC pooled** | **80** | **12.962** | **8.100** | **8.733** | **73/80** |
| Clang 19, separate | 24 | 14.657 | 14.186 | 9.536 | 1/24 |

The three GCC blocks produced identical loadable images per variant.
Median within-round ratios (not quotients of the medians above) were
0.6393 vs before (95% interval 0.6139–0.6430), 0.9362 vs Rust
(0.9293–0.9403), and 1.0026 for the two identical baseline arms
(0.9962–1.0224). Intervals use 5,000 paired bootstrap resamples; they
are descriptive, not corrected for selection. Program peak RSS stayed at
640 KiB, vs 1,056 KiB for Rust. Clang's before/after images were identical:
there is **no Clang speedup** and it remains slower than Rust here.

Across 33 primed GCC builds (12 + 6 + 15) the median rose from 212.029
to 261.649 ms, paired ratio 1.2389 (1.2098–1.2763). The optimized helper
is additional code, not a replacement for the portable path. The ELF
file grew from 35,640 to 44,056 bytes; `.text` grew from 14,503 to 23,207
bytes. These are not measurements of heap use or of building the compiler.

## Same arithmetic, both ways

The official sources print the same nine-decimal energies on all three
fixtures, but that does **not** mean they have identical internal state.
Thorn computes `dx * (mass * mag)`, Rust computes `(dx * mass) * mag`.
Thorn adds all kinetic energies before subtracting the potentials, while
Rust interleaves them. At 200,000 steps 30 of the 35 binary64 state words
differ between the official sources. This difference predates the change.

Two isolated controls, using the same inputs and output checks, matched
the operation order in each direction. Each ran 48 balanced rounds with
the two baseline arms, candidate and three Rust builds. All times in ms:

| Shared order | Before | After | Rust | Rust +AVX | Rust native | After faster vs standard / AVX / native |
|---|---:|---:|---:|---:|---:|---:|
| Thorn order | 14.769 | 8.421 | 10.759 | 10.643 | 9.007 | 45 / 45 / 42 |
| Rust order | 25.733 | 8.004 | 9.317 | 8.564 | 8.298 | 47 / 47 / 42 |

For each order, the baseline and candidate in both language modes and
all three Rust builds agreed on all 35 state words (position, velocity
and mass for five bodies) and the two printed energies at 0, 1, 2, 3, 4,
5, 7, 25, 97, 1,000, 10,000, 65,535, 200,000 and 401,123 steps. These
were separate instrumented runs, not the timed binaries.

In an additional 42-round check of the *official*, differently grouped
sources, the candidate beat stock Rust in 41 rounds and Rust +AVX in 37.
Against `-C target-cpu=native` it was a statistical tie (8.095 vs
8.137 ms; paired ratio 0.9972, interval 0.9907–1.0023). The official
result is not a claim to beat every CPU-specific Rust build.

## Controls and limits

- All 2,280 suite output checks passed: 38 programs × four labels ×
  (small, medium, warm-up and 12 large runs), allowing trailing whitespace.
  The other 37 emitted byte-identical C in both modes and had identical
  GCC loadable images excluding build IDs. Their geometric means changed
  by −0.16% runtime, −0.004% RSS and −0.46% primed build time. The two
  runtime and six build slowdowns above 3% in paired medians did not
  repeat over 36 extra runs or 15 extra builds. This does not rule out
  smaller effects.
- Stack Machine and Spiral remained ahead of Rust (45/48 and 48/48).
  The suite's raw tally of lower runtime medians stayed at 23/38.
  N-body gained one; an unchanged Primality executable crossed the line
  in noise. Both Primality arms beat Rust in 30/36 further rounds.
- 2,960 additional comparisons against stock checked exact output, status
  and diagnostics, including 640 zero divisions and 400 bounds failures.
  They covered N=3–6, both language modes, zero/negative trips, cell
  snapshots, signed zeros, underflow/overflow and extreme magnitudes,
  repeated writes, suffixes and live locals. Builds exercised release,
  forced scalar dispatch, sanitizers, debug allocation and unoptimized
  code. The non-x86 and non-Linux gates were also checked by preprocessing
  the emitted body, **not** on physical non-x86 or non-Linux hardware.
- Local formatting, Clippy (warnings denied), 207 workspace tests and
  both GCC sanitizer golden suites passed. The experimental compiler
  reproduced identical C and CLI files in three stages and its stage 2
  passed the new fixtures and all three N-body inputs in both modes.
  This last check is targeted, not a full bootstrap/web verification.

## Reproduce

Use the [same setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the baseline above and this revision in separate directories. The
large input SHA-256 is `d43574be921c54215a1e05bb2fc0c1a4b63dd2aea4bbfd5b9ebc11a2685943e2`.

```sh
compare -t 22 --rounds 44 --build-rounds 12 --seed 188127 --json focus.json
compare --rounds 12 --build-rounds 6 --seed 188105 --json suite.json
compare -t 22 --rounds 24 --build-rounds 15 --seed 188127 --json repeat.json
THORN_CC=clang compare -t 22 --rounds 24 --build-rounds 6 --seed 188127 --json clang.json
```

Those commands verify the effect independently. For the paired protocol,
use the same-baseline and cyclic-rotation procedure in the linked setup.
For the Thorn-order control, copy `sol.rs` outside the suite, compute the
two `mass * mag` factors first and multiply each by `d[k]`, and put the
kinetic terms in a separate first pass with the three squares summed
left to right. For the Rust-order control, copy `sol.th`, replace each
factored update with `dx * b[j].m * g` or its matching axis and body,
remove the factor assignments, and move the kinetic update into the
outer energy loop before its pair loop. Compile the Rust variants with
the stock flags above, then separately append `-C target-feature=+avx`
and `-C target-cpu=native`. For untimed state checks compare each
round-tripping Thorn float as binary64 against the corresponding Rust
`to_bits()` value. Leave the official sources untouched.
