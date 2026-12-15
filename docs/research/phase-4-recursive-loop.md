# Keeping empty calls out of recursive loop frames

Phase 4, [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Base `ceab2af7fe8699289b95f82131ba2ee3351ce4cc`, tested code and
fixtures tree `ddd54d1d01a6ff27d61f302835a048086f4317a6` (before this
write-up). Same 38 programs, inputs and release options. **No change
to the search, builtin functions or arithmetic checks.**

## What changed

Only small, integer-only self-recursive routines ending in a loop over
a local followed by a local result qualify. The entry executes the
ordinary prefix, including early returns. If the loop guard is zero it
returns the result. Otherwise a private, non-inlined helper runs the
original loop and returns the result. The helper receives the **current**
parameter and prefix-local values. Re-reading the guard is a plain local
load. The C compiler can inline the entry into the helper and avoid the
cost of a recursive call and its stack frame for leaves.

The [recognizer](../../compiler/src/codegen/recursive_loop.rs)
requires local-only stores, at most six incoming scalar values and at
most 96 visited statement, place and expression nodes. It excludes
nested loops, other calls, closures, managed values, in-out parameters
and repeated-modulus state. There is no new lowering of checked
operations. The entry point, library ABI, freestanding, no-allocation
and breakpoint paths do not use the split. This is a code-generation
heuristic, not a guaranteed improvement for every recursive function.

On these x86-64 builds both GCC and Clang inlined the short entry.
The larger GCC frame for **non-empty** calls (64 to 80 bytes including
the return address; Clang stayed at 64) can matter for deep recursion.
ELF text changed by −8 bytes for GCC and +64 for Clang.

## Same work?

[Task 29](../../bench/tasks-phase4/29-nqueens) reads 15 boards:
1 through 13, then 12 and 13 again. Each implementation starts anew
without symmetry shortcuts, memoization or changed pruning. All visit
the lowest free column first. Thorn uses checked signed 64-bit integers;
Rust and C++ use 32-bit unsigned masks and 64-bit counts. For a full
mask of at most 8191, the blocked mask stays inside the board.
Consequently `full ^ blocked` equals `full & ~blocked` (bitwise
complement), and subtracting the isolated low bit clears exactly the
same bit as XOR. The left diagonal shifts by one before masking
(theoretical maximum 16382, observed 16352); the right shifts by one
after combining (observed maximum before shift 4960).

An independent row-by-row oracle tested each column against the
positions of earlier queens, without using the bit masks to select
moves. Instrumented copies of the original and new Thorn C, Rust,
C++ and the oracle each produced the same preorder trace: four
little-endian 16-bit values per node (full, occupied, left, right),
90,206,888 bytes, SHA-256
`837a01ab3a76468837dc09b6d88e7b7e911232fd5938be4641e42aa0ab70b0fd`.
That is 11,275,861 states (7,135,305 branching, 3,960,827 dead ends,
179,729 complete placements) and 11,275,846 edges. Timing used
**uninstrumented** binaries.

## Timings

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7,
rustc 1.92.0. Full-process elapsed milliseconds including parsing
and output; median peak RSS in KiB via `wait4`. One pinned CPU, one
warm-up per variant, repeated shuffled balanced rotations, output
checks after every process. Times below are separate medians; ratios
are medians of paired elapsed times (lower is better), with 95%
percentile intervals from resampling rounds. These describe one host,
not other machines or successive benchmark suites.

Before changing the compiler, three separate timing blocks put
GCC Thorn / stock Rust at 1.0249 [1.0177, 1.0287], 1.0299
[1.0241, 1.0343] and 1.0279 [1.0217, 1.0321]. Only 13 of
136 rounds favored Thorn. This was a small, repeatable loss.

| 48 rounds each | Before | After | Stock Rust | After/before | After/Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|---:|
| CPU 8 GCC | 73.397 | 68.241 | 72.169 | .9377 [.9305, .9444] | .9601 [.9496, .9666] | 39 |
| CPU 8 Clang | 72.819 | 68.131 | 72.169 | .9376 [.9329, .9455] | .9520 [.9398, .9587] | 41 |
| CPU 7 GCC | 72.191 | 67.670 | 70.769 | .9360 [.9318, .9421] | .9588 [.9524, .9641] | 44 |
| CPU 7 Clang | 71.527 | 67.433 | 70.769 | .9429 [.9369, .9472] | .9546 [.9463, .9578] | 46 |

Both blocks had unchanged Thorn peak RSS (640 GCC, 768 Clang)
versus 1,036 Rust. In the first block C++ took 71.774 ms with
1,536 KiB RSS. The second block substituted an explicitly split
Rust variant for C++.

### Controls, not scoreboard entries

Another 30 balanced rounds on CPU 8: GCC Thorn 67.663 ms,
unmodified Rust 71.409. All variants below visit the same search
in the same order. “Split” moves the loop into a separate function,
passing in the free mask only when nonzero. “Forced” adds
`#[inline(always)]` to the entry and `#[inline(never)]` to the
loop. “XOR” uses Thorn's two spellings (free = full XOR blocked;
subtract the isolated bit). Signed uses that form with i64 values,
including ordinary negation. Checked additionally uses
`-C overflow-checks=yes` and checked doubling in place of shifting
the left diagonal. The latter controls match this positive input,
not every language-level corner case.

| Rust variant | ms |
|---|---:|
| Split | 71.021 |
| Forced split | 79.003 |
| Forced split + XOR | 68.630 |
| XOR only | 97.758 |
| Signed | 75.924 |
| Checked | 72.246 |
| Checked + forced split | 67.835 |
| Unmodified, `-C target-cpu=native` | 66.345 |

The closest checked port **ties** (Thorn/Rust .9970
[.9851, 1.0113], 16/30 wins). Native-tuned Rust beats default
Thorn (1.0220 [1.0088, 1.0333], 7/30 Thorn wins).

For a **two-sided** CPU-native check over 30 more rounds, we added
`-march=native` to Thorn's C compiler. Rust took 66.261 ms;
GCC Thorn changed 70.688 → 66.512 (after/Rust 1.0008
[.9849, 1.0219], 15/30 wins), Clang 74.349 → 66.078
(.9966 [.9756, 1.0031], 17/30). No clear lead on native flags.

Other board sizes on CPU 8, 20 rounds each, repetitions per process
as shown. Same parsers, totals and output checks. Both Thorn builds
beat **stock** Rust by median after the change, but the forced-split
Rust control leads on the two smallest cases. These are extra
measurements, not additional benchmark wins.

| Size × repetitions | GCC before | GCC after | Clang after | Rust | Forced split Rust |
|---|---:|---:|---:|---:|---:|
| 8 × 1200 | 7.245 | 6.501 | 6.801 | 7.039 | 6.332 |
| 10 × 100 | 10.833 | 9.821 | 10.097 | 10.280 | 9.511 |
| 11 × 25 | 27.027 | 25.290 | 24.929 | 26.225 | 28.829 |
| 12 × 5 | 27.580 | 25.837 | 25.830 | 26.867 | 29.849 |
| 13 × 1 | 30.802 | 28.910 | 29.047 | 30.386 | 33.737 |

### Builds and other programs

Forty paired builds with a primed runtime and no executable-cache hits
on CPUs 5–8 took 104.672 → 108.563 ms for GCC (1.0220
[.9879, 1.0460]) and 170.450 → 175.014 for Clang (1.0177
[.9851, 1.0576]). Twenty GCC pairs with empty caches took
1,043.032 → 1,004.945 ms, paired ratio 1.0308 [.9073, 1.0879].
Separate medians and median paired ratios can point in opposite
directions. A small build cost is possible; no build win claimed.

The 38-program GCC screen used stock, a separate stock build as a
noise control, the candidate and Rust. Six primed builds per Thorn
arm; two small outputs plus one large warm-up and twelve large timed
runs per arm. All 2,280 output checks passed, plus 228 separate
before/after Clang checks. Only N-Queens changed in either dialect's
emitted C or either compiler's default-dialect loaded images
(`objcopy -R .note.gnu.build-id -O binary`). Over the other 37,
the after/before geometric means of separate medians were 1.00193
for runtime, 1.00000 for RSS and 1.00315 for primed builds.

N-Queens alone moved from behind to ahead (72.453 → 68.672 ms,
Rust 71.051). Both separate and paired medians went from 33 to
34 of 38 faster than stock Rust. **Not 34 established wins:** the
count with paired upper bound below 1 went from 31 to 30; after the
change, Anagrams, Orders, Matmul and Primality overlapped parity
and Brackets, Expr Eval, Shortest Path and JSON were slower.
The unchanged programs can move around the threshold. Whole-suite
runtime geometric mean vs Rust was .75969 → .76005: no evidence
of an aggregate speedup. This is a focused benchmark result.

For each other task with a paired median more than 3% worse on
runtime, RSS or build, we repeated with 28 timed rounds and 12 builds
per Thorn arm. Base convert's runtime ratio fell from 1.0315 to
1.0108. Build ratios on Base convert, Text wrap, Trie and Primality
went from 1.0782, 1.0316, 1.0521 and 1.0373 to 1.0174, 1.0028,
1.0014 and 1.0297 respectively. All these retest intervals include
1. No confirmed >3% regression, not a bound on every small cost.
The N-Queens screen build ratio was 1.0320 [.8360, 1.0999];
see the longer focused measurements above.

## Correctness

The committed fixtures exercise mutation before the split, early
returns, empty loops and checked accumulation overflow. The compiler
test checks both dialects and six fallback shapes. Private differential
checks used four other scalar routines (including two recursive calls in
one loop). For both v0 and v1, before and after with GCC and Clang
matched a Python oracle on 5,402 rows and agreed exactly on ten
overflow failures each, including first-fault messages and prior
output. The GCC candidate also matched with debug allocation and
sanitizers and with optimization disabled. A separate review exercised
3,995 rows and ten traps per compiler and dialect, verified 14 v1
fallback cases, and independently recomputed the board trace.

Formatting, strict Clippy and 224 workspace tests passed. Both GCC
release golden checks passed (ASan + UBSan, then UBSan, both with
float-cast-overflow; leak detection disabled for ASan). The separate,
pinned-seed bootstrap `--verify` passed including identical stages 1–3,
1,340 sources, 645 exact structured diagnostics and the standalone
golden test. The standalone compiler does not implement this new
optimization. The optional browser test was not run. No Windows or
macOS timing claim.

## Reproduce

Use the [two-checkout instructions](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the base above. SHA-256 of `bench/tasks-phase4/29-nqueens/tests/3.in`:
`97a062b7f61efd37c288b933ae6322d6758e71ec565b09d0bc95837ea2214216`.

```sh
compare -t 29 --rounds 48 --build-rounds 40 --seed 29031 --json queens.json
THORN_CC=clang compare -t 29 --rounds 48 --build-rounds 40 --seed 29032 --json clang.json
compare --rounds 12 --build-rounds 6 --seed 29006 --json suite.json
```

Those commands recheck the comparison, not the exact private order.
Focused runs used `thorn build`, `rustc --edition 2021 -C opt-level=3`
and `g++ -O2 -std=c++17`. Use Python `random.Random(seed)`, shuffle
once for warm-up, then shuffle that list and shuffle all its cyclic
rotations per block. Time the child process from before fork through
`wait4` with redirected input and output. Use CPU 8 unless noted.

- Baseline: seeds 29001 (40 rounds, GCC, Rust, Clang, C++), 29017
  (48 on CPU 7, GCC and Rust), 29018 (48, GCC and Rust).
- Seed 29031: GCC before, Rust, GCC after, Clang after, Clang before,
  C++. 29032: CPU 7, GCC after, Rust, GCC before, Clang after, Clang
  before, forced-split Rust.
- 29034: GCC after, Rust, then Rust controls in table order. 29260:
  native GCC after, Rust, GCC before, Clang after, Clang before.
- 29050 + board size: GCC after, Rust, GCC before, Clang after,
  forced-split Rust. Repeat that board as the only size in the input.
- GCC / Clang primed pairs: seeds 29160 / 29161; GCC empty caches
  292222. Randomize the order of two builds then run that order and
  its reverse. For the suite, shuffle the three Thorn build labels and
  rotate as above, then include Rust for execution, adding the task
  number to the seed for runtime. Retest seed 29140.
- Focused runtime intervals use 4,000 paired resamples each with
  seed 29028. Builds reuse their order RNG for 4,000 resamples; suite
  intervals use 4,000 resamples with seed 424242 across tasks.
