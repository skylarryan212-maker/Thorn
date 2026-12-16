# Indexed decimal rows and private bucket appends

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Comparison with [#155](https://github.com/skylarryan212-maker/Thorn/pull/155),
`8bc338803d91e32d18b53cadda9f82f40f524862`. Compiler and tests tree
`475edd598cb4b512abcfc3f95d568f3decec79e3` before reporting.

**[Cycle Audit](../../bench/tasks-extended/40-cycle-audit) took
23.84 ms instead of 47.19 ms in the full Linux/GCC run.**
Stock Rust took 34.19 ms and C++ took 44.10 ms.
Thorn's peak process RSS fell from 30,848 to 15,376 KiB.
Primed builds cost 38 ms more in that run. No benchmark program,
input, flag, runner or language rule changed.

## Same graph, less work to build it

All three sources implement iterative Kosaraju. They build adjacency
lists in both directions in input order, search outgoing edges from
ascending roots and flood the transpose in reverse exit order. All
outgoing edges are scanned again for the statistics. All retain duplicate
links and self-loops.
Rust uses `usize` entries, C++ uses `int`, and Thorn keeps signed 64-bit list
entries with its existing adaptive-width tables for cursors and groups.

The frozen input (3,081,286 bytes, SHA-256
`b54230e88c042f04cd34496a78024c745bfcb4acdaac0947be6a45567ded120f`)
has 65,536 vertices and 264,273 edges. It includes 3,040 self-loops and
6,172 duplicate edges beyond first occurrences. The solution has 3,552
components and 134,496 crossing edges. In separate, untimed copies, dump
each outgoing row length and entries, then the same for the transpose,
then each vertex's component ID (decimal, one trailing space per value).
All 725,154 values matched byte for byte across before/after Thorn,
stock Rust and C++, and all four alternate implementations below.
The trace SHA-256 was
`8879d71c0bdddea3839a833f2cb5448953521a963679591ddd132c4052080ef7`.
The ordinary 2,560 output bytes matched too.

In an instrumented 25-round GCC pilot, median line creation and
edge parsing plus insertion took 8.35 and 37.74 ms respectively,
compared with 9.51 and 7.70 ms for the two searches. Rust parsed
and inserted edges in 19.31 ms. These diagnostic times include
instrumentation and are **not** the reported end-to-end results.
A separate GCC prototype kept the full searches: 53.89 ms unchanged,
31.15 ms reading straight from the input, 31.33 ms counting edges but
parsing them twice, 23.81 ms retaining and replaying a checked prefix.

## Two guards, independent of graph algorithms

1. [Indexed rows](../../compiler/src/codegen/indexed_rows.rs).
   Standard input is still read eagerly. Keep only a header (0–8 rows)
   when the sole remaining use of the line list is a sequential read
   at the start of a top-level, unit-step range. Reject list aliases,
   writes or other reads, and any observable uses of the split fields
   besides immediate, ordered integer conversions. The common
   [reader](../../compiler/src/codegen/stream_row.c) accepts 2–4
   columns, optional minus, 1–7 decimal digits, one ASCII space between
   columns and a final LF. Nine available bytes per field cover each
   bounded read. On a miss, resume at that row with ordinary splitting,
   conversion and assignment. Missing lines report the actual length;
   the original range end is evaluated once. Preserve break, continue,
   the last loop binding and any subsequent reads of the header.
2. **Optional capacity planning.** If the rest is only 1–4 appends of
   parsed local integers to distinct local tables of integer lists, check
   that the tables are nonempty, exclusively owned, no longer than the
   row count and contain only empty null rows. Limit the batch to
   1,024–1,048,576 requested records with enough remaining bytes even
   for the shortest possible rows. Save only a contiguous prefix with
   ordinary short decimals and all bucket indices nonnegative and in
   bounds. Short values fit signed 32 bits; each count fits unsigned
   32 bits. Temporary rows and counts together take at most 32 MiB
   before allocator overhead. Allocate each touched list for its
   counted writes and replay every append in order. No values or
   cursor positions from a failed row are committed. Restore final
   scalar bindings and run the checked path from the first miss.
   In particular, negative indices retain their usual Thorn behavior.

## Timed results and controls

Linux x86-64 AMD EPYC 9V74, GCC/G++ 14.2.0, Clang 19.1.7, rustc 1.92.0.
Fresh whole processes with one warmup and randomized order per round.
Times are medians in ms. Ratios are medians of within-round ratios.
[Default 41](https://github.com/skylarryan212-maker/Thorn/blob/2c9aa7bdac64af24f79ce1de4c12db214b25fc0a/bench/report/current-scorecard.md) · [raw data](https://github.com/skylarryan212-maker/Thorn/blob/2c9aa7bdac64af24f79ce1de4c12db214b25fc0a/bench/report/current-scorecard.json).

| CPU / compiler / seed | Rounds | Before | After | Stock Rust | Stock C++ | After / Rust | Wins vs Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 GCC full suite, 40873 | 33 | 47.19 | 23.84 | 34.19 | 44.10 | 0.685 | 32 |
| 7 GCC, 40874 | 55 | 50.61 | 23.30 | 34.26 | 44.11 | 0.680 | 54 |
| 6 Clang, 40875 | 55 | 52.80 | 24.93 | 35.82 | 49.04 | 0.689 | 53 |

The C++ baseline uses G++ on the GCC rows and Clang++ on the Clang row.
Stock Rust used 16,144 KiB peak RSS, G++ 13,424 KiB
on CPU 8. These are process high-water marks, not just heap sizes.

The following private controls are separate from the scorecard. The
reservation variants keep the same searches, store pairs, count bucket
lengths and reserve exact space in ordinary nested vectors. The faster-input Rust variant assumes a
valid fixture and folds digits between ASCII spaces and LF. The C++
reservation and native controls always use G++. Native builds use original
programs and add only `-march=native` or `-C target-cpu=native`.

| CPU | Rust reserve | Rust reserve + digit fold | G++ reserve | Thorn native | Rust native | G++ native |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 7 | 25.88 | 25.25 | 28.24 | 24.65 | 34.49 | 43.07 |
| 6 | 26.78 | 26.18 | 29.13 | 24.82 | 35.66 | 45.35 |

On CPU 7, an additional 37-round private Rust control used one flat edge
array plus offsets per direction instead of nested vectors, with the same
digit fold and unchanged traversal order. It took **19.67 ms**
vs 24.60 ms with reserved vectors, 34.82 ms stock
Rust, 23.06 ms GCC Thorn and 23.21 ms Clang Thorn
(Python whole-process timer, not the scorecard). Flat Rust won this
comparison. Beating the repository programs does not mean beating all
hand-tuned code.

## Costs and scope

| Measurement | GCC before | GCC after | Clang before | Clang after |
| --- | ---: | ---: | ---: | ---: |
| Primed build ms, seven builds | 351.20 | 394.88 | 391.10 | 416.48 |
| Empty compiler caches ms, eight pairs | 1213.19 | 1309.38 | 1036.11 | 1064.56 |
| GNU size text bytes | 22,883 | 24,980 | 23,828 | 25,909 |

Empty-cache builds used CPU 6, reversing order every other pair. They
include the runtime build but not toolchain installation or OS cache
flushing. Primed builds compile a new executable with the runtime cached.

Separate CPU 7 whole-process medians in ms include program startup. A
Python driver checked exact output after each fresh process. It used
one warmup, randomized order (seed 40876), 101 rounds for the two
small fixtures, 31 for sparse, nine above the batch limit and 19 for
each other case.
The whitespace variant uses tabs and CRLF; the stock C++
scanner skips spaces and LF, not tabs or CR, so we omit it on that input.

| Input | GCC before | GCC after | Clang before | Clang after | Rust | G++ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First fixture | 0.620 | 0.642 | 0.700 | 0.690 | 0.801 | 1.294 |
| Second fixture | 1.069 | 0.882 | 1.142 | 0.958 | 1.140 | 1.706 |
| 64K chain | 9.499 | 6.835 | 10.016 | 7.313 | 8.887 | 9.767 |
| 64K ring | 9.218 | 6.187 | 9.731 | 6.329 | 8.968 | 9.783 |
| 200K repeated self-loops | 16.208 | 9.388 | 16.491 | 9.338 | 7.752 | 11.348 |
| 256K star edges | 20.405 | 11.832 | 21.360 | 12.279 | 10.156 | 16.005 |
| Sparse, 12,800 edges | 4.842 | 4.356 | 4.997 | 4.457 | 5.647 | 5.959 |
| 100K vertices / 500K random edges | 148.728 | 55.401 | 147.935 | 55.114 | 101.277 | 102.396 |
| Whitespace variant | 58.136 | 53.072 | 55.541 | 54.732 | 42.594 | - |
| 1,048,577 edges, outside batch limit | 116.707 | 55.212 | 119.025 | 55.667 | 41.563 | 49.069 |

Build time increased in all 14 CPU 7 recheck pairs: 332.97 → 398.82 ms
(median paired ratio 1.205×). At CPU 7 medians it takes three full-input
runs to recover that cost. The 32-byte fixture was about 22 µs
slower on GCC, with just 43/101 paired wins (median ratio 1.025×).
This is not a reliable small-input gain. Stock Rust still won on repeated
self-loops, the star, whitespace and the over-limit graph. The last case
still uses the indexed reader without batching. A stream missing the
short-decimal grammar can incur a scratch allocation without a payoff.

## Verification and regressions

- The full default run checked all 5,576 outputs. For the three stored
  fixtures per workload, GCC and Clang each matched all normalized
  reference answers, with byte-identical before/after outputs (492 checks).
  Only Cycle Audit changed emitted C in either language mode or the
  native load images. All 40 others, including Stereo Meter, were unchanged.
- Across 771 private and official inputs, candidate GCC and Clang in both
  language modes matched the original program's exit, output and diagnostic
  bytes (3,084 cases). Stock Rust and C++ matched all 136 strict-format
  cases. The cases covered threshold boundaries, very large counts, signed
  and negative indices, extended whitespace, alternate bytes, malformed
  rows, integer overflow and unconsumed input.
- Independent review compared the original and corrected emitted C under
  GCC with plain allocation and UBSan: 161 successful cases and 109
  expected panics agreed. One hundred valid cases also matched an
  independent bitset reachability oracle.
- The other 40 workloads had geometric means (after / before) of 1.0071×
  runtime, 1.0001× peak RSS and 1.0161× primed build. An increase above
  3% in separate medians or within-round ratios flagged Caesar and Spiral
  for runtime; neither repeated in 101 more rounds on CPU 7 (paired
  medians 1.001× and 1.008×). Stereo Meter still measured 8.44 ms vs
  10.25 ms Rust. No peak RSS flag.
- The same screen flagged 17 non-target builds. We repeated 14 pinned
  pairs each on CPU 7 with a primed runtime, reversing the order every
  other round. Two still flagged. In another 40 pairs on CPU 8, paired
  build ratios (median [14th, 27th ordered ratios]) were:
  - 07-anagrams: 0.988× [0.966, 1.007]
  - 30-maze: 0.997× [0.982, 1.020]

  No other workload showed a repeatable slowdown above 3%.
- Ten non-graph variants under GCC debug allocation with ASan + UBSan
  matched on 120 cases (63 successes and 57 expected panics). These
  include shared, prefilled and emptied tables and 2–4 columns. The
  reviewer separately tested seven four-column variants (91 matches).
  See the [guard tests](../../compiler/tests/indexed_rows.rs) and
  [missing-row diagnostic](../../tests/panic/indexed_missing.th).
- Formatting, strict Clippy, 239 workspace tests, golden debug allocation,
  ASan + UBSan, separate UBSan, Python benchmark tests, the source token
  report check and the pinned three-stage bootstrap with browser check
  all passed. The independent stage-2 compiler accepted 713 valid
  programs and rejected 645 invalid ones, with no fixture failures.
  These timings only cover Linux.
