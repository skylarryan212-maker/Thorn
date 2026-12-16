# Streamed decimal rows and circular integer products

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Against `a69964ceea3dabdbeed7951e719955a6ef929c0a`, compiler and tests tree
`155b8cc21e4ebd992cebb8c4bb0d83f14d584829` before reporting. No changes
to benchmark sources, workloads, flags, runner, language rules or arithmetic.

**[Stereo Meter](../../bench/tasks-extended/41-stereo-meter) took 8.54 ms
instead of 19.03 ms, vs 10.35 ms in repository Rust and 15.56 ms in C++.**
The primed build cost about 33 ms more. Hand-tuned Rust can still win.

## Where the time went

The large fixture has 240,017 stereo frames (2,917,965 bytes; SHA-256
`d6527140186391762331fdca25e743952d3eecc10e836684c23658a594b6db79`).
All three programs use all 17 coefficients for each channel of every
frame: 8,160,578 signed products. History carries across 1,024-frame
blocks. Keep floor division after crossfeed, not truncation or rounding
per tap. All print 234 full blocks and one final 401-frame block.

In a Linux/GCC pilot, removing the filter while keeping the meter took
19.42 → 10.53 ms. A checksum through the input stages cost 2.72 ms for
lines, 6.87 ms through splitting and 9.34 ms through integer parsing.
These diagnostic programs do less work and their times
are not additive. Separate full-work generated-C prototypes took
12.51 ms with just a short-row reader, 13.62 ms with just a vector dot
product and 8.43 ms with both. The results below use unmodified programs
and actual compiler builds.

## Two independent guards

- [Decimal rows](../../compiler/src/codegen/stream_row.rs). The program
  already streams lines from its single use of standard input. A private
  whitespace unpack into 2–4 fields, each immediately converted with
  `int` in order, can read directly from the active block. Neither row
  nor fields can have other observers. The [reader](../../compiler/src/codegen/stream_row.c)
  needs nine available bytes per field and accepts only an optional
  minus, 1–7 digits, a single space between fields, and LF at the end.
  Eight-byte scans use the same digit test as `rt_fill_ws_ints`.
  It neither refills nor consumes anything on a miss. A block boundary,
  short tail, CRLF, plus sign, wrong arity or malformed number goes to
  the normal reader, unpack and checked conversions. Successful values
  are stored in order with the usual list bounds and copy-on-write checks.
- [Circular dot products](../../compiler/src/codegen/ring.rs). A local,
  single-use list of 8–64 signed 32-bit constants drives 1–4 independent
  integer sums. A cursor counts down with wrap. At position `p` in a
  length-`n` ring, physical slot `j` gets coefficient `(p-j) mod n`:
  read sequentially from `n-1-p` in the doubled, reversed table. The
  cursor returns to `p` after exactly `n` terms. Preserve the last loop
  binding. Require valid position and lengths, zero initial sums, and
  sum of coefficient magnitudes at most `2^32-1`. The
  [AVX2 helper](../../compiler/src/codegen/ring.c) checks signed i32
  sample width and uses signed 32×32→64 products, 64-bit sums and a
  scalar tail. Even a rejected sample's signed low half has magnitude
  at most `2^31`, so every possible partial sum is bounded by
  `2^31 * (2^32-1) < 2^63`. No observable result changes unless all
  channels pass. Otherwise run the original loop in order, including
  first overflow and index errors.

The second path is limited to optimized hosted Linux x86-64 builds
with GCC 12+ or Clang 16+ and a runtime AVX2 check. The compiler does
not assume every machine can execute these instructions.

## Results and controls

Linux AMD EPYC 9V74; GCC/G++ 14.2, Clang 19.1.7 and rustc 1.92.0.
Whole-process wall medians in ms, including input and output, one warmup
and randomized order. Ratios use the median of within-round comparisons.
See the [default run](https://github.com/skylarryan212-maker/Thorn/blob/8bc338803d91e32d18b53cadda9f82f40f524862/bench/report/current-scorecard.md) and
[raw 41-task data](https://github.com/skylarryan212-maker/Thorn/blob/8bc338803d91e32d18b53cadda9f82f40f524862/bench/report/current-scorecard.json).

| CPU / compiler | Rounds | Before | After | Stock Rust | Stock C++ | After / Rust | Wins vs Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 GCC, full suite | 33 | 19.03 | 8.54 | 10.35 | 15.56 | 0.820 | 31 |
| 7 GCC | 67 | 19.89 | 8.75 | 10.81 | 16.28 | 0.806 | 64 |
| 7 Clang | 67 | 18.23 | 8.57 | 10.57 | 19.77 | 0.810 | 66 |
| 6 GCC | 55 | 19.55 | 8.67 | 10.73 | 16.17 | 0.806 | 55 |

In the full run, Thorn stayed at 988 KiB peak RSS vs Rust 3,724 KiB
and C++ 5,552 KiB. In the CPU 7 checks it stayed at 640 KiB under GCC
and 768 KiB under Clang. All are process high-water marks, not just
heap usage. Thorn already read in blocks; stock Rust and C++ materialize
the entire file. The hand-streamed versions below used only 1,036 KiB
for Rust and 1,664 KiB for G++.

For the CPU 7 GCC run (seed 8877), private Rust and C++ controls
read 64 KiB blocks with a similar signed decimal word scan. These
assume valid benchmark input. They retain the original output, 64-bit
accumulators, taps and complete per-frame work. The first keeps the
original wrap; the others realign the coefficients as above. Build
settings are stock unless marked native (Rust `-C target-cpu=native`,
G++ `-O3 -march=native`).

| Control | Rust ms | G++ ms |
| --- | ---: | ---: |
| Stream only | 7.65 | 10.71 |
| Stream and realign | 8.45 | 9.87 |
| Stream and realign, native | 7.89 | 7.98 |

In the CPU 6 comparison (seed 28491), add explicit AVX2 in a separate
function with width checks to the streaming, realigned controls. Rust
took **7.84 ms**, G++ 9.06 ms and Clang++ 8.91 ms against Thorn's
8.67 ms. These controls change the input handling and require an AVX2
host, not just a compiler flag. Their results are not baseline scores.
The win over the repository sources is not a general lead over tuned code.

## Costs and scope

Primed builds in the full run were 166.58 → 199.95 ms. Nine builds
per variant on CPU 7 gave 160.79 → 195.09 ms for GCC and 217.00 →
238.67 ms for Clang. Another 14 GCC pairs on CPU 7 gave 153.74 →
193.94 ms. That cost takes roughly 3–4 large executions to
recover. The two-frame example rose by about 59 µs under GCC and 56 µs
under Clang, including startup (61 runs). The 1,051-frame case was
about even. Other GCC trials: 196,608 alternating extreme frames
14.70 → 7.50 ms, 200,000 silent frames 11.70 → 6.94 ms and 112,323
random frames 11.11 → 5.36 ms (9.13 ms with CRLF, which misses the
row guard), 25 runs each. A million frames repeating a random sequence
took 94.50 → 44.80 ms over 11 runs.

Disabling only the vector path (`-DTHORN_NO_RING_AVX2`) gave
13.03 ms vs 19.62 ms before and 8.79 ms with both changes,
with Rust at 11.04 ms (GCC, CPU 8, 43 rounds). This is not a physical
non-AVX2 test. No claim for Windows or macOS performance.

## Regression checks

- All **5,576** output checks in the 41-program scorecard passed.
  The other 40 programs emitted identical C in both language modes.
  GCC and Clang produced identical loaded code and data: 78 of 80
  comparisons matched directly, two differed only in the GNU build-ID
  note (Reverse Words/GCC and K-means/Clang). Small, medium and large
  fixtures across both compilers and both revisions gave 492 normalized
  checks and byte-identical outputs in all 246 before/after pairs.
- Other-40 geometric means of after/before medians: **1.0010× runtime,
  1.0000× peak RSS and 1.0111× primed build**. A >3% screen on either
  separate medians or median paired ratios flagged FizzBuzz and Text
  Wrap runtime. In 101 more rounds on CPU 7 their paired medians
  were 0.995× and 0.992×. No non-target RSS flag.
- Of 16 non-target build flags, 15 came from separate medians. In
  14 additional CPU-pinned pairs each for those 15, reversing the build
  order every other round, Maze and Message Index still exceeded 3% by
  one or both measures. In 40 pairs on CPU 8, their paired build ratios
  were 1.011× [0.995, 1.034] and
  0.991× [0.970, 1.007]. RLE, flagged only by the original
  paired ratio, gave 0.990× [0.971, 1.005] over 40 pairs.
  Brackets here use the 14th and 27th ordered ratios. No repeatable
  slowdown above 3% confirmed on other programs.
- Untimed copies of GCC and Clang before and after, repository Rust and
  C++ agreed with direct Python convolution on all 240,017 frames:
  both dot products, both scaled values and both clamped values. SHA-256
  of that sequence of six little-endian signed 64-bit values per frame:
  `f93baad49477b09051af765480a84054a12337977ae56aca2cadc2de9e3ae130`.
- 406 differential cases, including 118 failures, matched exit status,
  stdout and stderr across GCC baseline, new GCC in both modes, new
  GCC without the AVX2 helper and new Clang. Included malformed and
  boundary-crossing rows, wider integers, clipping and partial blocks.
  A separate 2,088 valid-width Python sums matched at every starting
  position for ring lengths 8–11, 16, 17, 31, 32, 63 and 64, including
  the final binder. See [guard tests](../../compiler/tests/stream_ring.rs)
  and [ordered overflow](../../tests/panic/circular_overflow.th).
- Formatting, strict Clippy, 237 workspace tests, golden debug allocation,
  ASan + UBSan and UBSan separately passed. The pinned three-stage
  bootstrap reproduced its output, including a successful stage-2
  browser check, 711 valid programs accepted and 645 invalid rejected.
