# Signed products in bounded integer contractions

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Base `112cace18fcafe2ad2b41e33c522f4bc8b5aefbd`. Measured compiler
and tests tree `cf3a334f4a56f70bd7da867c7094c8b1c7ae416f` before this
report and the handoff note. No edits to benchmarks, inputs, expected
outputs, build flags or language rules.

## Change

The [existing proof](../../compiler/src/codegen/contraction.rs) recognizes
a fresh zero row updated in order by `row[j] += x * source[j]`.
The input prefixes must be rectangular, the row private, rows and columns
at least 16, and the common dimension positive. A scan finds unsigned
maximum magnitudes A and B. For nonzero factors the compiler checks
`A <= (INT64_MAX / terms) / B`, so **every** product and partial sum
fits, not just the final answer. Shape or bound failure keeps the checked
loop and its first error. The proof and the allocation, indexing, scalar
selection, row append and final loop variable are unchanged.

When both maxima also fit `INT32_MAX`, each signed factor is exactly
represented by the low 32 bits of its 64-bit slot. The new
[row helper](../../compiler/src/codegen/contraction.c) uses AVX2
`vpmuldq` to multiply four pairs into **64-bit** results and adds them
to four independent 64-bit sums. No reordering the terms within a sum.
Unaligned copies avoid extra alignment and aliasing assumptions. A scalar
tail covers the last zero to three columns. There is no second scan and
no narrowing of storage or partial sums.

Only optimized Linux x86-64 builds with GCC 12+ or Clang 16+ include the
helper, and then only for a program with the recognized loop. The target
attribute is confined to the helper. A run-time CPU check outside the
loops selects it. No AVX2, wider factors (including `INT32_MIN`), or
`-DTHORN_NO_CONTRACTION_AVX2` retain the existing bounded i64 path if
proved safe.

## Same work

[Matrix Multiply](../../bench/tasks-phase4/34-matmul) reads two 400×400
signed i64 matrices, entries −99 through 99. Thorn, Rust and C++ each
compute the full product once in i,k,j order: 64,000,000 multiply-adds;
400 terms per cell. Even the absolute prefix bound is only 3,920,400 per
cell. Thorn uses nested rows and per-row subtotals, Rust and C++ flat
arrays. Parsing, allocation and overflow semantics in general differ;
none of the fixture operations overflow. All print the trace, grand sum
and first ten entries of row zero.

For a stronger check than these outputs, instrumented copies of generated
C (before and after with both compilers), repository Rust and an AVX2
Rust control dumped both inputs and the **entire** result. All matched
Python integer dot products on the 2, 24 and 400 fixtures. For the last,
the 3,840,000-byte A,B,C transcript (row-major little-endian i64) had SHA-256
`98d1a81ca7a06c116a8c02333c2bb6265b67e6160da36bbdc5fcd0be815dc762`.
No instrumentation in timed binaries.

## Timings

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc 1.92.
Wall ms, lower is better, including process startup, parsing and I/O.
Ratios are median within-round ratios, not quotients of the listed
medians. Brackets are 95% percentile intervals from 10,000 resamples of
paired rounds. They characterize these runs on this host.

The first **baseline-only** pairs were inconclusive. On CPU 8, GCC/Rust
was 0.9895 [0.9613, 1.0101], 52/96 faster; on CPU 7, 1.0116
[0.9908, 1.0374], 43/96. A 48-round pilot after the change measured
31.63 → 14.19 ms vs 29.77 ms for repository Rust. The following are
separate 72-round confirmations per CPU, including a matched Rust control.

| CPU | Build | Before | After | Stock Rust | Matched Rust | After / stock Rust | Wins vs stock |
| --- | --- | ---: | ---: | ---: | ---: | --- | ---: |
| 8 | GCC | 31.96 | 14.30 | 31.11 | 15.34 | 0.471 [0.448, 0.489] | 70/72 |
| 7 | GCC | 31.72 | 14.21 | 31.31 | 15.06 | 0.469 [0.452, 0.496] | 67/72 |
| 8 | Clang | 31.41 | 14.66 | 31.11 | 15.34 | 0.479 [0.463, 0.505] | 70/72 |
| 7 | Clang | 30.88 | 14.69 | 31.31 | 15.06 | 0.478 [0.471, 0.506] | 70/72 |

Matched Rust uses the stock parser, layout and i64 cells. It checks the
same magnitudes, prefix bound and AVX2 availability once, then calls a
non-inlined `#[target_feature(enable="avx2")]` row function. Broadcast x
as i64, use unaligned 256-bit loads, `_mm256_mul_epi32`,
`_mm256_add_epi64`, store, then scalar tail; retain the original loop
otherwise. The new GCC path / matched Rust was 0.934 [0.917, 0.942]
on CPU 8 and 0.938 [0.930, 0.949] on CPU 7. Most of the gain over
repository Rust comes from doing the same arithmetic with packed
instructions, not from the language itself.

A separate 48-round control on CPU 8 found:

| Variant | ms |
| --- | ---: |
| GCC after / AVX2 helper disabled | 14.13 / 28.81 |
| Repository C++ / Rust | 47.54 / 30.45 |
| Repository Rust with `-C target-feature=+avx2` / `-C target-cpu=native` | 17.76 / 15.00 |
| After with `-march=native`, GCC / Clang | 14.00 / 14.62 |
| Rust with i32 cells / same with native targeting | 14.70 / 9.54 |

The last control changes both input and result storage, products and
partial sums to i32, keeping trace and grand total i64. That is valid on
this fixture, not in general; **tuned Rust still wins**. None of these
alternative flags or sources count toward the official comparison.

## Limits and cost

Private square controls (same six arms as the confirmations, CPU 8,
24–96 rounds) also checked output against Rust with overflow checks on.
GCC after/before was 0.803 at 127, 0.654 at 200, 0.519 at 301 (sparse),
0.493 at 399 (larger factors), 0.445 at 401 and 0.426 at 512. With
400×400 and left factors above `INT32_MAX`, the existing i64 path
ran: 1.004 [0.991, 1.022]. Tiny inputs are different. At 64 the
interval crossed parity. At 24 (middle fixture) GCC went from 0.765
to 0.804 ms, 1.060 [1.027, 1.098]. A 240-round repeat on
CPU 7 found 0.708 → 0.756 ms at 24 and 0.665 → 0.724 ms at 2 under
GCC. Disabling the helper brought these back to 0.700 and 0.666 ms.
Even the 2×2 case, which never enters the vector loop, pays for
the dispatch-enabled binary. Under Clang the corresponding increases
were about 0.05 ms too. These are whole-program times, not per-row
costs.

Peak RSS on CPU 8 for the large fixture was 5,996 → 6,000 KiB
under GCC, 6,136 → 6,136 KiB under Clang and 5,964 KiB for stock Rust.
Executable text grew from 18,485 to 24,800 bytes under GCC and from
20,218 to 26,622 under Clang, including CPU feature detection.

| Build (ms) | Before | After | Median paired difference [95% interval] |
| --- | ---: | ---: | ---: |
| GCC primed (24) | 262.2 | 279.3 | +18.5 [+8.2, +25.8] |
| Clang primed (24) | 333.8 | 343.5 | +8.0 [+1.5, +18.4] |
| GCC cold (6) | 1,111.2 | 1,119.2 | +14.4 [−51.1, +55.3] |
| Clang cold (6) | 995.1 | 1,002.8 | +7.7 [−56.1, +51.6] |

## Other 37

The full screen (GCC before, duplicate before, after, Rust) verified
2,280 outputs across 38 tasks: two small, one warm-up and 12 measured
runs per executable. A Clang before/after check added 228. Only task 34
changed generated C (both v0 and v1) or loaded GCC/Clang images
(`objcopy -R .note.gnu.build-id -O binary`).

Across the other 37, geometric means of after/before medians for elapsed
time, peak RSS and primed build time were 1.0011, 1.0000 and 1.0107;
duplicate before/before was 1.0019, 1.0000 and 1.0013. Screening either
the separate medians or paired median at >3% flagged 15 programs:
two time flags, 14 build flags, one overlap. In 36-round / 12-build
retests, Spiral and Topological Sort time ratios fell to 1.016 and
0.968. Two original build flags needed 28 further pairs: Brackets
0.994 [0.956, 1.028], Orders 1.018 [0.989, 1.066]. Topological Sort
also had a build flag in the retest, then 1.010 [0.996, 1.037] in 24
CPU-pinned build triplets, versus 1.021 for the duplicate baseline.
No repeatable >3% slowdown on the other programs was confirmed.

GCC after / Rust across all 38: geometric mean 0.708. 38 lower separate
medians, 37 lower paired medians, **36 with 95% paired intervals below
one**. Base Convert and Primality crossed parity. The two base copies
got 38 and 37 lower separate medians respectively, both with 34 clear
wins. Only Matrix Multiply changed code. Do not interpret changes on
identical binaries as additional wins.

## Checks

- [Golden rows](../../tests/run/bounded_contraction.th) include both
  signs, results beyond i32, 0–3 scalar tail entries, wide factors and
  cancellation. A [panic case](../../tests/panic/contraction_prefix.th)
  overflows the third sum although the fourth would be in range.
- A private rectangular oracle (seed 34991) covered 340 valid cases,
  196,573 cells against unbounded Python integers, and 80 matching
  panics (status 101, exact stdout and stderr). This included ragged
  and padded rows, extrema and zero products. Nine executables:
  GCC and Clang before, after in both language modes, after with the
  helper disabled, and GCC after with ASan + UBSan.
- Formatting, strict Clippy, 231 workspace tests, golden debug allocation and
  two sanitizer runs, and pinned-seed three-stage bootstrap passed. Independent
  stage 2 accepted 705 valid sources and rejected 645 invalid ones.
  These local runs omit the optional browser test. Disabling the
  helper is not a physical non-AVX2 host test. No Windows or macOS
  speed claim.

## Reproduction

Use the [scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard).
Large input SHA-256:
`37c1d5d681423e86a4084bd090ab9dfbf4f396735fdae302b0bbb6270d4a2127`.

```sh
compare -t 34 --rounds 72 --build-rounds 24 --seed 34800 --json matrix-gcc.json
THORN_CC=clang compare -t 34 --rounds 72 --build-rounds 24 --seed 34800 --json matrix-clang.json
compare --rounds 12 --build-rounds 6 --seed 34080 --json suite.json
```

These independently check the effect, not the exact private schedule.
Use release compilers, stock `thorn build`, `rustc --edition 2021 -C
opt-level=3` and `g++ -O2 -std=c++17`. Pin timed programs to the given
CPU using the scorecard child timer through `wait4`; check outputs after
each exit. Shuffle each list with Python `random.Random(seed)` for one
discarded warm-up, then repeatedly shuffle the list and the order of its
cyclic rotations, truncating the last block. Bootstrap seed 8028 per
ratio. Build samples exclude a first build; clear the full-program cache
each time and the runtime cache too for cold trials.

- Baseline CPU 8 / 7: seeds 34108 / 34107, GCC before and Rust.
  Confirmations: seeds 34800 / 34700, GCC before/after, Clang
  before/after, Rust, matched Rust. Primed/cold builds use the first
  four with seeds 34234 / 34334.
- Sensitivity: CPU 8 seed 34900, GCC after, Rust, native GCC after,
  native Clang after, native Rust, AVX2 Rust, matched Rust, i32 Rust,
  native i32 Rust, disabled GCC and Clang after, C++.
- Square sensitivity: seed 35100 + size, same arms as the confirmations.
  Size 24 uses test 2. Else generate A then B with Python seed 34890 +
  size, uniform signed integers from −99 to 99. At 301 use ±3 and ±7,
  drawing only if a fresh uniform sample <0.1, zero otherwise. At 399
  use ±70,000,000 and ±1,000; at 400 use 2³¹ + [1,8000] and ±5.
  Tiny repeats use CPU 7 seed 35700 + size, before, after and disabled
  for GCC then Clang.
- Suite: seed 34080 plus task number, GCC base, duplicate base,
  candidate, then add Rust after builds for timing on CPU 8. Clang
  base/after check with 34180 plus task number. Retests use 34400
  plus task number without Rust.
  Further build pairs: 34700 plus task number, GCC before/after.
  Pinned build triplets: CPU 8, 35800 plus task number, GCC before,
  duplicate before and after. Other builds were not pinned.
