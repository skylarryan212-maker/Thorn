# Minimum spanning forest: a bounded decimal input fast path

The unchanged [minimum spanning forest](../../bench/tasks-phase4/28-mst)
went from **43.898 ms to 34.425 ms** on Linux/GCC. The repository Rust and
C++ solutions took **38.982 ms** and **83.118 ms**. This is an input parsing
improvement, not a new graph algorithm. It does not beat every Rust
implementation and it does not eliminate Thorn’s higher memory cost.

## Same graph, same decisions

The large case has 150,000 nodes and 500,000 undirected edges. All three
programs read the whole input and process every edge in ascending
(weight, u, v) order using Kruskal’s algorithm with path halving and
union by size. They swap roots only for a strictly smaller first tree.
There are 106,503 adjacent ties on weight, one also on u and no duplicate
triples. Stability therefore does not change the order. In independent
Python and instrumented Thorn (both versions), Rust and C++ replays,
all 12,000,000 sorted bytes agreed (little-endian 64-bit fields;
SHA-256 `406e92a34f96c4922f99cbbaca47e6cb556ede14b684e397c11b4df34f82a6aa`).
There were 837,091 path-halving steps and 54,204 swaps. The forest uses
148,298 edges with total weight 26,303,936,658 and maximum 999,980.
All 1,702 components count, including 1,698 isolated nodes.

- Rust parses unsigned integers lazily over the input string. C++ uses
  a byte cursor and `strtoul`/`strtoull`. Both use 64-bit weights and
  32-bit endpoints, parent indices and sizes. Both use unstable sorts.
- Thorn still materializes all 1,500,002 signed 64-bit integers and
  constructs 64-bit tuples. It already packed the observed ranges into
  20 + 18 + 18 bits, stably sorted those keys in byte passes, then
  decoded them. Parents are 64-bit and the size list stays narrow
  (32-bit here, able to widen). Bounds and arithmetic checks remain.

## The compiler change

For a single direct `stdin.split.map{int(_)}` in a hosted program,
[code generation](../../compiler/src/codegen/mod.rs) now calls a
[shared runtime helper](../../compiler/runtime/thorn_rt.h),
`rt_fill_ws_ints`. First parse **one** value, then use the regular
checked push. This keeps the same parsing and list growth order.
That push leaves a unique non-null list; fill only its spare slots,
then repeat. No extra list, reservation, or per-element dispatch.
Per-row splits, multiple input reads, explicit separators, other
bases, recovered conversions and changed mappings stay on their old
paths.

With at least eight bytes remaining, the loop uses the runtime’s bounded
eight-byte load. For ASCII digits, subtracting 0x30 or adding 0x46 sets
no high bit and neither carries nor borrows across a byte. On the first
non-digit at least one result sets its high bit. Any effects in later
bytes are irrelevant. For 1–7 digits followed by the existing split
whitespace, zero-pad on the left, join decimal pairs and then groups
of four and eight, and write to an available slot. The
largest possible value is 9,999,999. Shifts stay in 8–56 and trailing
zeros are counted only on nonzero masks.

A short tail, signs, longer words, repeated whitespace or an unexpected
delimiter hands the unconsumed word to the original `rt_next_ws_int`
scan for the rest of that fill. Later fills may use the fast path
again. No speculative value is committed. No UTF-8, range, error or
ownership rule changed. The standalone compiler does not need to
implement the shortcut. No benchmark source, input or flags changed.

An earlier inline attempt also sped up the forest but increased
Shortest path’s primed build time by 3.9% [2.5%, 5.5%] in 40 paired
builds. That attempt is **not** the patch here. Moving the loop to
the runtime compiles it once instead of once per program.

## Measurements

Base `9b31033f16f6a3605688bfb38b82552db1cea136`; implementation and tests
tree `aed8ef4bc379b1ba24271b825ea5643755ceeaa6` before this report.
Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc 1.92.0.
Release `thorn build`, Rust edition 2021 `-C opt-level=3`, G++ `-O2 -std=c++17`.
Fresh processes on one pinned CPU, including startup, parsing and output;
one warm-up per arm, then shuffled balanced rotations. Peak RSS via
`wait4`. Times are medians. Intervals on within-round median ratios
use a 95% percentile bootstrap (3,000 resamples in the main block).
All 294 outputs in this block matched exactly.

| 48 rounds | Before ms | After ms | After / before | After / Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|
| GCC | 43.898 | 34.425 | 0.788 [0.775, 0.797] | 0.883 [0.873, 0.896] | 41/48 |
| Clang | 43.801 | 34.339 | 0.786 [0.777, 0.794] | 0.884 [0.872, 0.893] | 46/48 |

GCC won 42/48 pairs against the old version. All arms had outliers
above 1.3× their own median; none were removed. GCC peak RSS was
28,044 → 28,040 KiB; Clang 28,180 KiB both ways. Rust used 19,348 KiB,
C++ 20,080 KiB. The timer’s empty-process floor was 384 KiB. The
`size` text column grew by 724 bytes under GCC and 820 under Clang.

In 24 separate instrumented pairs the parsing portion fell from
17.567 to 8.505 ms. Input reads (5.178 → 5.187 ms), key sorting
(5.307 → 5.230 ms) and union work (6.371 → 6.399 ms) moved much
less. Those timings use separate diagnostic builds, not the
official release binaries.

### Rust controls

Private diagnostics keep the entire edge order, graph algorithm and
answers. In this separate block Thorn took **34.626 ms**. Hand-tuned
Rust won by changing either input parsing or edge representation.

| Rust variant, 36 rounds | ms | Peak RSS KiB |
|---|---:|---:|
| Repository | 38.875 | 19,348 |
| Stable tuple sort instead of unstable | 47.235 | 26,004 |
| Signed 64-bit tuples, parents and totals, 32-bit sizes, unstable | 44.356 | 23,828 |
| Above, also collect all parsed words first | 51.982 | 35,604 |
| Above, also use stable tuple sort | 62.473 | 39,700 |
| Repository plus a similar short-decimal scanner | 32.634 | 19,344 |
| Repository with packed keys instead of tuples | 31.048 | 15,504 |
| Scanner and packed keys together | 25.366 | 15,504 |

The scanner uses safe slices, a little-endian 64-bit load, the same
digit test and ordinary unsigned parsing for unsupported words.
It retries the fast path per word, not per fill. Packed Rust uses n
to set endpoint width, checks all fields fit a single 64-bit composite
key and sorts those keys directly. These versions do not fall back for
wider keys. The signed controls align data layout, not checked arithmetic
or the sorting implementation. These are diagnostic comparisons on the
official inputs, not evidence of a general language lead.

### Alternate edge distributions

Each row is a distinct 240,000-edge graph. All 525 outputs matched.
The nine-node case, full of one-digit values, was inconclusive
(0.985 [0.954, 1.021] paired). Wide weights trigger the ordinary
parser and exceed the packed-sort width. Rust remains much faster
on that distribution.

| 24 rounds, ms | GCC before | GCC after | Rust |
|---|---:|---:|---:|
| Nine nodes, weights 1–7 | 10.608 | 10.541 | 12.870 |
| Weights 1–50 | 16.663 | 14.205 | 19.316 |
| Weights 1–90,000 | 18.072 | 15.136 | 17.923 |
| Weights 1–900,000,000 | 39.731 | 39.001 | 17.971 |
| Mostly weights 1 or 2 | 16.547 | 14.460 | 18.045 |
| Doubled spaces | 18.204 | 17.646 | 18.175 |
| Leading space | 18.173 | 15.352 | 16.857 |

## Regression screen

The 38 programs ran under GCC before, an independent duplicate of
that build, GCC after and Rust. Each had two smaller cases and
12 large-input rounds plus warm-up (2,280 comparisons). Clang ran
before and after on all cases too (228 comparisons). The four versions
agreed byte-for-byte, as did the two Clang builds. The large Reverse
words and Caesar expected files need the scorecard’s normal trailing
whitespace normalization: the first lacks the final newline, the
second omits trailing spaces that all solutions preserve.

The embedded runtime header changed in **all** emitted files. Outside it the
v0/v1 program bodies and the GCC and Clang loaded images matched
on 36/38 tasks, including the 11 earlier optimization targets. Image
checks used `objcopy -R .note.gnu.build-id -O binary`, not whole ELF
files with build-dependent filenames. Build comparisons use a primed
runtime with empty executable cache, six rounds per arm in the screen.

Separate median times put Thorn ahead of Rust on 31 → 32 tasks;
paired median ratios gave 31 → 31. The forest moved from 1.126
to 0.879, while **unchanged** Orders moved from 0.9998 to 1.0066
[0.927, 1.027]. The number of paired intervals entirely below one
went from 28 to 31. Only the forest win is attributable to this
change. Over the other 37, the geometric mean after/before ratios
were 0.9991 for runtime, 1.0000 for peak RSS and 1.0010 for builds.

The screen showed no >3% paired runtime or RSS increase. Eight
unchanged-program build times crossed that point threshold: Reverse
words, N-body, Edit distance, Orders, LRU, Topological sort, Matrix
multiplication and KMP. On fresh 12-build, 28-run blocks only KMP
repeated it. Original / duplicate / candidate build times were
211.56 / 210.26 / 231.57 ms on the screen and 206.53 / 206.46 /
217.14 ms on recheck. Paired increases were +7.75% then +4.25%
[1.2%, 11.8%] over the original and +7.50% then +3.87% against
the duplicate. Duplicate/original ratios were 0.993 then 0.997.
Orders versus Rust was 0.971 [0.957, 0.988] on retest, Matrix
multiplication 0.938 [0.906, 1.006]. Neither program’s loaded code changed.

KMP’s GCC compile used a precompiled header before and after (`-H`).
The only preprocessed change (`-E -P`) was the helper declaration;
the precompiled header added 99 bytes, the runtime object 1,304 bytes.

Additional KMP primed builds used randomized pair order followed
by the reverse and checked each loaded image against the original.
The larger blocks did not establish a repeatable >3% penalty;
they cannot exclude small changes in build time.

| Toolchain and CPUs available | Pairs | Before ms | After ms | Paired ratio [95% interval] |
|---|---:|---:|---:|---:|
| GCC, one | 60 | 202.66 | 203.99 | 1.003 [0.999, 1.010] |
| GCC, four | 60 | 207.45 | 206.22 | 0.987 [0.980, 0.997] |
| Clang, one | 24 | 229.30 | 230.57 | 1.005 [0.993, 1.022] |

The two changed programs each got 40 more runtime rounds and 18
primed builds under GCC. Intervals use 4,000 resampled paired
medians here. A duplicate stock arm supplies a noise check.

| Workload | Before ms | After ms | Rust ms | After / before | Primed build ms before → after |
|---|---:|---:|---:|---:|---:|
| Minimum spanning forest | 43.764 | 34.128 | 38.718 | 0.778 [0.767, 0.783] | 201.250 → 184.267 |
| Shortest path | 222.945 | 220.284 | 105.206 | 0.991 [0.980, 1.010] | 305.213 → 281.969 |

The forest won 40/40 pairs against Rust, ratio 0.880 [0.872, 0.889].
Shortest path is **not** another win. Its peak RSS was 13,552 →
13,550 KiB. The programs do different work: Thorn queues paths to
any unsettled neighbor while Rust queues only improvements, and
Thorn caches each source even though the 20 queries start at
distinct nodes. This patch does not change those policies.

Primed build ratios were 0.916 [0.890, 0.953] for the forest and
0.929 [0.860, 0.953] for Shortest path. A separate 40-pair check
of Shortest path with the build pinned to one CPU gave 369.59 →
357.92 ms (0.954 [0.934, 0.970]). With empty **runtime and executable**
caches in 20 pairs on four CPUs it was 1,138.87 → 1,143.95 ms
(0.998 [0.979, 1.036] paired); no clear cold-build difference.

Clang’s separate 24-round recheck gave 43.191 → 33.975 ms for the
forest (Rust 38.219 ms). Shortest path was 215.377 → 217.470 ms
(1.012 [0.994, 1.055], duplicate stock 1.008 [0.991, 1.061]).
Its peak RSS stayed at 13,692 KiB. A 72-pair runtime recheck on
the same Clang binaries gave 219.918 → 218.957 ms (0.993 [0.982,
1.003] versus stock and 1.000 [0.993, 1.017] versus duplicate
stock); the apparent slowdown did not repeat. Clang primed builds fell from
257.91 to 239.47 ms for the forest and 315.49 to 301.72 ms for
Shortest path. The `size` text increases on Shortest path were
724 bytes under GCC and 740 under Clang.

## Correctness

The two new [selection and error tests](../../compiler/tests/decimal_prefix.rs)
and [run fixture](../../tests/run/decimal_prefix.th) cover both language
modes, fallback, mutation and aliasing. Private direct-read comparisons
matched status, stdout and stderr for 4,266 cases across both modes,
including 3,900 errors. Each mode also checked a 112,000-value stream
against independently generated integers. Selected runs used GCC
ASan + UBSan with float-cast-overflow and the debug allocator.

An independent private review exercised the runtime helper on
11,111,110 one-to-seven-digit spellings including leading zeros,
16,384 inner-loop lane/byte/offset combinations, 0–7-byte tails and
guarded spare capacities from 0 to 11 with a malformed sentinel,
with GCC (ASan + UBSan) and Clang. Stock and candidate command-line
behavior matched on 447 inputs, including 241 rejections, per compiler
and mode (GCC/Clang × v0/v1, 1,788 comparisons), plus alias fixtures.
An independent stage-2 compiler recheck in each mode also passed the
three forest fixtures and the alias test. These checks are separate
from the official benchmarks.

Formatting, strict Clippy and 223 workspace tests passed. The optional
browser test was not run. Both release golden passes (GCC ASan + UBSan,
UBSan alone, both with float-cast-overflow; leak detection off for
ASan) passed. The pinned-seed three-stage bootstrap with `--verify`
passed unchanged, including 1,338 ordinary sources, 645 exact JSON
diagnostics and standalone golden tests. No Windows or macOS timing
claims.

## Reproduce

Use the [two-checkout instructions](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the base above. Large input SHA-256:
`8591758ce07a3eb7dcac43870c6c833c4113efa80fc986ebce0afa716368d11c`.

```sh
compare -t 28 --rounds 48 --build-rounds 18 --seed 28101 --json forest.json
THORN_CC=clang compare -t 28 --rounds 24 --build-rounds 24 --seed 28116 --json clang.json
compare -t 20 --rounds 40 --build-rounds 18 --seed 28112 --json path.json
compare --rounds 12 --build-rounds 6 --seed 28006 --json suite.json
```

These reproduce the comparison, not the exact private controls.
For the main block shuffle GCC after, GCC before, Rust, C++, Clang
after, Clang before with Python `random.Random(28101)` for warm-up,
then shuffle this order and its cyclic rotations each block. For
the Rust controls use 28102 with Thorn/GCC after first, then the
table order. For the suite and focused build recheck use 28006 and
28112 respectively (28116 for Clang); add the two-digit task number
for runtime order. Build order is randomized over stock, duplicate
and candidate rotations. For the two-arm GCC builds of Shortest path,
shuffle each pair, then run both that order and its reverse. Use
seed 28160 with CPU 8 for 40 primed pairs and 282222 with CPUs 5–8
available for 20 cache-empty pairs. The 72-round Clang recheck used
seed 282260 and order candidate, stock, duplicate. Follow-up GCC
screen retests use seed 28140 and the same per-task runtime offset.
For the additional primed KMP pairs use the two-arm pattern above,
seeds 282351 (GCC core 8), 282352 (GCC cores 5–8), 282353 (Clang
core 8).

For the alternate graph rows use one Python `random.Random(282812)`
across rows, choosing u and v independently with `randint(1, n)`, then
w with `randint(1, k)`. Each graph has 240,000 edges and n = 90,000
except the first (n = 9). Use k = 7, 50, 90000, 900000000, 20000,
80000, 1000000. On row five replace w with `w % 2 + 1` at zero-based
indices above 500. On row six put two spaces between u and v at
every hundredth edge including zero. On row seven start with a space.
Timing seeds are 28103 through 28109, order after, before, Rust.
