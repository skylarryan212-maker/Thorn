# K-means: find the first minimum for eight rows at a time

On Linux/GCC the unchanged [K-means program](../../bench/tasks-phase4/26-kmeans)
took **24.398 ms instead of 40.915 ms**, versus the repository's Rust
at **32.557 ms** and C++ at **49.157 ms**. Peak program memory stayed
flat. The tradeoff is a longer build. A Rust control with explicit
vector instructions beat GCC and statistically tied Clang, so this is not a general
lead over Rust.

## Same work?

All three solutions start with the first 16 of 150,000 points and run
12 complete Lloyd iterations on the large input. That is 28,800,000
binary64 squared distances and 1,800,000 assignments, each with two
coordinate additions, a count update and an ordered addition to the sum
of squared errors. No early exit, approximation or regrouping of sums.
The lowest index wins ties. Centroids with zero assignments stay put.

- Thorn seeds the minimum with the first distance. Rust and C++ start
  at infinity: 28.8 million comparisons rather than 27 million. This
  is equivalent on these finite inputs, not necessarily for NaNs.
- Thorn scans the split input twice for separate coordinate columns
  and creates fresh accumulators per iteration. Rust reads pairs once
  into tuples and clears reusable arrays. C++ uses paired `strtod`
  reads, separate columns and reusable arrays. These are end-to-end
  measurements including parsing, allocation, startup and output.
- The before/after comparison holds all those choices fixed. Only the
  compiler changed; no benchmark, input, expected output or peer edits.

## How the compiler does it

The [hosted C backend](../../compiler/src/codegen/argmin.rs) recognizes
independent searches of the form:

```text
for i in range(n):
    x = rows[i]
    best = 0; d = score(x, columns[0])
    for j in range(1, k):
        q = score(x, columns[j])
        if q < d: best = j; d = q
    sums[best] += x; total += d
```

Here `score` stands for a matching expression tree, **not** a call.
Only binary64 additions, subtractions and multiplications on one to
four row values and one to four candidate columns qualify. No names,
distance formula or fixed data sizes are assumed. The two ranges must
have unit step, and the inner limit and input lists must not be written
by the body. A short suffix can add to or subtract from other numeric
locals or list entries at the winning index. Reject other control flow,
calls and dependencies on changing search state.

With both lengths at least eight and every input list proven long
enough, the [vector helper](../../compiler/src/codegen/argmin.c)
computes two sets of four rows together. Each row still compares
candidates in order. A strict comparison and bit selection preserve the
earlier value on equality, signed-zero ties and unordered comparisons.
The driver keeps `-ffp-contract=off`; there is no reassociation, fused
multiply-add, reciprocal approximation or relaxed math.

Only pure scoring runs ahead. For each row, restore both loop variables,
row values, winning index, best score and last score. Replay ordinary
checked updates in input order, preserving rounding, bounds diagnostics,
copy-on-write and integer widening. Do not hold list pointers across
writes. Leftovers and failed guards run the existing scalar loop.
The optimized path requires a compatible optimized Linux x86-64 build
(GCC 12+ or Clang 16+, ordinary binary64 evaluation) and a runtime
AVX2 check. Other platforms keep the scalar path.

## Results

Baseline `1abbfc39d8976fd8b4f1b83c28372ee197995f62`. Linux x86-64,
AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7 and rustc 1.92.0.
Release `thorn build`, Rust edition 2021 `-C opt-level=3`, G++
`-O2 -std=c++17`. One pinned CPU, fresh processes, one warm-up per arm,
randomized balanced rotations. Every output checked. RSS from `wait4`.
Times are medians. Ratios are medians of paired wall-time ratios with
95% percentile intervals from 3,000 paired resamples.

| Block | Before ms | After ms | Rust ms | After / before | After / Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|---:|
| GCC, 48 | 40.915 | 24.398 | 32.557 | 0.593 [0.583, 0.604] | 0.746 [0.738, 0.762] | 44/48 |
| GCC, another 35 | 40.054 | 23.670 | 31.990 | 0.595 [0.594, 0.599] | 0.755 [0.744, 0.767] | 32/35 |
| Clang, same 48 | 42.882 | 20.899 | 32.557 | 0.486 [0.482, 0.490] | 0.641 [0.631, 0.652] | 46/48 |

Peak RSS stayed at 5,504 KiB for GCC and 5,632 KiB for Clang. Stock
Rust used 5,796 KiB and C++ 6,512 KiB. Primed builds (runtime
cached, executable not cached) took **232.07 → 281.48 ms** with GCC
in 15 pairs, a median paired increase of **46.94 ms** [24.73, 69.72].
At about 16.5 ms saved per run, it takes roughly **three runs per
build** to repay that on this fixture. A single build-and-run can
therefore be slower. Clang builds were noisy: 306.13 → 305.44 ms
in 12 pairs, paired change +16.99 ms [−65.20, +31.54]. Build
intervals use 5,000 paired resamples. In those separate blocks each
candidate still beat stock Rust in 11/12 runtime pairs.

### Additional controls, not scorecard replacements

- In the 48-round block a scalar Rust version using two passes over
  split input, separate columns, fresh accumulators, first-distance
  seeding and checked counts took **39.064 ms**. With one paired
  parse, reused buffers, first-distance seeding, checked counts and a
  hand-written two-vector AVX2 search using `std::arch`, Rust took
  **20.926 ms**. GCC / tuned Rust was 1.164 [1.144, 1.177];
  Clang / tuned Rust was 0.995 [0.982, 1.003].
- In the 35-round block, unmodified Rust built with
  `-C target-cpu=native` took **29.100 ms**. The GCC candidate won 32/35.
- In 16 GCC rounds per variant, append the first three points to the
  large input for a three-row scalar tail. Vary the header as below.
  For ties, repeat the first eight points to fill the original 150,000
  rows before appending. Six executables agreed on each output before
  timing. With four centers the scalar fallback still loses to Rust;
  eight is close to a tie, and with just one iteration Rust still wins.

| Centers | Iterations | Before ms | After ms | Rust ms | Tuned Rust ms |
|---|---:|---:|---:|---:|---:|
| 4 | 12 | 20.932 | 20.510 | 15.942 | 21.024 |
| 8 | 12 | 27.056 | 21.118 | 20.890 | 17.763 |
| 17 | 12 | 43.206 | 24.747 | 34.445 | 21.749 |
| 48 | 12 | 102.048 | 37.054 | 80.832 | 36.503 |
| 16 | 1 | 11.726 | 10.190 | 10.047 | 9.010 |
| 16, ties | 12 | 39.458 | 22.192 | 30.588 | 19.488 |

## Correctness and regression checks

- Outside timed runs, the two GCC versions, Clang candidate and Rust
  agreed bit-for-bit on the ordered trace for all three official
  fixtures. Record the winning index, new count, input coordinates,
  minimum, last candidate distance, both partial bin sums and running
  squared error per row. The large case used 225,000 batches. SHA-256
  of the 1,800,000 little-endian `<QQ7d` records:
  `d4da267e70d24c0069bed7024ed64d81b91297e92286cdbcf6365ff67eff6955`.
  A Python reference also matched 180 generated cases (19,649 rows,
  238,742 distances), including repeated centers, signed zeros and tails.
- A different product-based search with shared lists passed 904 generated
  cases and 12 bound/overflow controls (11 expected panics). Exact
  standard output, error output and exit status agreed across v0/v1
  old/new GCC and Clang, a forced scalar path and a sanitized build.
- The 38-program GCC screen used the baseline twice as a noise control,
  the candidate and repository Rust. Small, medium, large warm-up and
  12 timed runs per arm yielded 2,280 checked outputs. Another
  228 Clang outputs passed. Only K-means changed generated C in v0
  or v1, or changed the GCC or Clang load image (GNU objcopy binary
  excluding the build ID).
- On the other 37, geometric means of after/before medians were
  0.9994 time, 1.0000 RSS and 1.0084 primed build (0.9949 against
  the duplicate baseline for builds). Reran all 11 non-target flags
  above 3% with 36 paired rounds and nine builds. Spiral and JSON,
  initially +3.5% and +3.8% time, measured 0.991 and 0.999. Only
  Install order and Trie still flagged on builds, both intervals
  overlapping 1. Another 30 primed builds each gave
  0.994 [0.959, 1.049] and 1.011 [0.987, 1.031] respectively.
  No repeatable regression over 3% was confirmed on the other 37.
- In the same screen, paired runtime ratios below Rust went from
  28/38 to 29/38. Intervals wholly below Rust went from 26 to 27
  (4,000 paired resamples). K-means was the only changed program.
  Not all 38 tasks use identical algorithms across languages.
- All 217 workspace tests, formatting, strict Clippy, ASan+UBSan
  and separate UBSan golden runs passed. Three bootstrap stages
  from the pinned seed agreed on C and CLI hashes. Stage 2 ran the
  positive and panic fixtures and all three official cases in both
  modes. No bare non-AVX2 host or native Windows/macOS timings here.
- Independent checks covered 2,304 comparisons across both modes and
  both C compilers, including 420 expected failures, plus 768 forced
  CPU-off cases, 12 official outputs and helper tests on ties,
  subnormals and non-finite values. The maximum four row lists, four
  columns and eight updates were also checked with aliases and tails.

## Reproduce

Use the [two-checkout setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the baseline above. SHA-256 of `bench/tasks-phase4/26-kmeans/tests/3.in`:
`522f146472f8959ba5b576614d8c82658482e3294ac98614e2378a4093e1d609`.

```sh
compare -t 26 --rounds 48 --build-rounds 15 --seed 26014 --json kmeans.json
THORN_CC=clang compare -t 26 --rounds 48 --build-rounds 12 --seed 26107 --json clang.json
compare --rounds 12 --build-rounds 3 --seed 26029 --json suite.json
```

These independently test the effect, not the private controls or exact
schedule. For the first block shuffle rotations of GCC after, GCC
before, Rust, C++, Clang after, Clang before, matched Rust and tuned
Rust. For the second, rotate GCC after, GCC before, Rust, Clang after
and native-target Rust with seed 26366.
