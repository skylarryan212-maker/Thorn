# Rearranging words without allocating a string per token

On [Spiral](../../bench/tasks/11-spiral), splitting the input took more
time than walking the grid. In a diagnostic build of the unchanged program,
the median split took 2.58 ms, the walk 0.65 ms and output 1.43 ms. Those
instrumented sections are not the whole-process timings below.

The compiler now recognizes a closed set of programs that split standard
input once, rearrange the resulting words and print joined lists. A slot
stores the start and byte length of a word in the immutable input cache,
instead of a reference to a separate string. If either field would not
fit, the slot encodes only the start and the reader scans to the same
whitespace boundary. Short words can go directly into the usual output
buffer. Lists keep their normal copy-on-write and bounds checks.

This is a representation choice, not a new operation or a Spiral recognizer.
The proof allows slices, reversals, appends, indexed pushes and row
transformations. It excludes mixed string sources, comparisons, escaping
words, arbitrary calls and unknown uses. A one-time integer read still
parses the ordinary string at its original source line. Review narrowed
the proof to exclude repeated parses in loops and map bodies, which could
otherwise newly allocate on each iteration. Keeping the input alive until
exit can cost memory on other distributions, especially whitespace-heavy
input. This is not a claim about every text workload.

## What was compared

- Baseline: `01f9d91f9f701be33a6fc610876b4d827e9ab7db`. Reviewed code
  and tests before this note: tree `e08eb950674c6bbd45d5d66b8ac5010d8280aa00`.
  The timing run preceded the review restriction. Rebuilding after it
  gave byte-identical generated C to the timed candidate for all 38
  programs and the matched control, both v0 and v1.
- No benchmark, fixture, flag or reference program changed. The official
  [Thorn source](../../bench/tasks/11-spiral/sol.th) uses row rotations,
  already lowered to a rectangular view on this input. The separate
  [Thorn control](../decisions/data/phase4/spiral.th) and
  [Rust](../../bench/tasks/11-spiral/sol.rs) instead both walk shrinking
  boundaries. Their collection storage, output buffering and allocation
  policies differ. The control never substitutes for the official entry.
- Linux x86-64 AMD EPYC 9V74, GCC 14.2 (`thorn build`, `-O2 -std=gnu11
  -ffp-contract=off`) and rustc 1.92.0 (`--edition 2021 -C opt-level=3`).
  Clang 19.1.7 was tested separately. The 300 × 300 fixture has ASCII
  separators, SHA-256 `2ca753a61c3a8d33fed25f6a843868a192d8ad34067c84a0c289a1a2942937e3`.
- Whole-process wall time from fork through wait4 including I/O, checked
  output and maximum resident program memory. An idle-host check preceded
  the blocks. Builds ran on CPUs 5–8; timed processes on CPU 8. A warm-up
  preceded shuffled, balanced rotations of before, the identical before
  executable again, after and Rust. Pooling combines only blocks with
  identical active images per variant.

## Measurements

Medians in milliseconds; the last column counts individual rounds where
the new Thorn program took less time than Rust.

| Program and block | Before | After | Rust | Lower than Rust |
|---|---:|---:|---:|---:|
| GCC official, focus | 5.608 | 2.284 | 3.319 | 44/44 |
| GCC official, suite | 5.728 | 2.320 | 3.389 | 12/12 |
| GCC official, repeat | 5.660 | 2.304 | 3.299 | 24/24 |
| **GCC official, pooled** | **5.640** | **2.299** | **3.310** | **80/80** |
| GCC matched, focus | 5.648 | 2.401 | 3.347 | 44/44 |
| GCC matched, repeat | 5.687 | 2.373 | 3.322 | 24/24 |
| **GCC matched, pooled** | **5.670** | **2.378** | **3.342** | **68/68** |
| Clang official | 5.858 | 2.431 | 3.382 | 24/24 |
| Clang matched | 6.079 | 2.613 | 3.447 | 24/24 |

GCC paired median after/Rust ratios: 0.6928 (95% interval 0.6863–0.7002)
official, 0.7174 (0.7010–0.7221) matched. These are medians of within-round
ratios, not quotients of the medians above. Intervals are descriptive
(5,000 bootstrap resamples of pairs, no correction for selection).

| GCC program | Before KiB | After KiB | Rust KiB | Primed build ms, before → after |
|---|---:|---:|---:|---:|
| Official | 8,956 | 3,072 | 4,496 | 178.87 → 184.55 (33 rounds) |
| Matched | 8,444 | 3,328 | 4,496 | 143.53 → 144.93 (27 rounds) |

The tradeoff is a possible small build cost. Paired build-time ratios
were 1.026 (0.998–1.051) and 1.024 (0.980–1.047). Runtime compilation was
primed, not included in each fresh program build. The six Clang build
rounds per program gave 261.5 → 272.3 ms and 205.4 → 205.0 ms.

## Controls and limits

- All 2,280 comparisons passed (38 programs × 4 labels × small, medium,
  warm-up and 12 timed large runs; trailing whitespace allowed). The
  other 37 had identical emitted C in both modes and identical GCC images
  (`objcopy -R .note.gnu.build-id -O binary`). Their geometric means
  changed by +0.07% time, +0.003% peak RAM and +0.11% build time. Four
  paired time increases over 3% and six such build increases did not
  repeat in 36 more timing rounds or 15 more build rounds respectively.
  This does not rule out smaller effects.
- Raw lower-time medians versus Rust were 23/38 both before and after.
  Spiral won; unchanged Orders moved from 38.130 to 38.356 ms around
  Rust's 38.340 ms, inside the same-binary variation. Lower time with
  no more peak memory went from 19/38 to 20/38. Stack Machine remained
  ahead (suite plus repeat: 62.097 vs 65.697 ms; 32/36 rounds).
- 714 additional before/after checks compared exit status and exact
  output and diagnostics, including 78 matching runtime errors. These
  included both language modes, independent expected results for valid
  grids, ragged and empty inputs, non-ASCII words, embedded zero bytes,
  output-buffer boundaries, list aliases, ordinary and debug allocators.
  A separate sanitizer build forced the wide-span fallback even on small
  inputs and disabled the rectangular view to exercise ordinary rotation;
  it did not allocate a multi-gigabyte fixture.

## Reproduce

Use the [same scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the baseline above and this revision in separate directories.

```sh
compare -t 11 --rounds 44 --build-rounds 12 --seed 188116 --json spiral.json
compare --rounds 12 --build-rounds 6 --seed 188105 --json suite.json
compare -t 11 --rounds 24 --build-rounds 15 --seed 188116 --json repeat.json
THORN_CC=clang compare -t 11 --rounds 24 --build-rounds 6 --seed 188116 --json clang.json
```

For the separate control, build `docs/decisions/data/phase4/spiral.th`
with each compiler instead of `bench/tasks/11-spiral/sol.th`, leaving
the Rust source and test files untouched. Run the focus and repeat blocks
and the Clang check. The stock scorecard's order and C++ column differ
from this run; use the paired protocol in the linked setup to repeat
the A/A comparison.
