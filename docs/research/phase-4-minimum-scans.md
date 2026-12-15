# Edit distance: checked forward minimum scans

On Linux/GCC with AVX2 the unchanged [edit-distance
program](../../bench/tasks-phase4/25-edit-distance) took **29.331 ms
instead of 57.923 ms**, versus **46.314 ms** for repository Rust and
**70.213 ms** for C++. Peak program memory did not change. It costs
more to build. This is a gain over the stock implementation, not a
limit on Rust: a hand-vectorized Rust control took **10.509 ms**.

## Same work?

All three programs use the first word for rows and the second for columns.
They initialize row zero with consecutive integers and column zero with
the row number. Each cell considers an insertion, a deletion and a
substitution (zero cost for matching characters). No transposition,
early exit, banding, different orientation or omitted cells. Each program
prints one result per pair and their sum. The large case has 1,200 pairs,
192,211 rows after initialization, **32,924,239 updates** and total
**71,441**. Lengths are 60–260 and 55–269 respectively. The task specifies
lowercase ASCII and uses `-` for an empty word. Only on ASCII do the
Rust and C++ byte comparisons match Thorn character indexing directly.

- Rust and C++ reuse two unsigned machine-word buffers, swapping them
  after each row. Thorn still creates a fresh signed 64-bit row filled
  with the row number on each iteration (33,116,450 slots in total).
- Thorn adds one to the minimum of up and left. The peers take the
  minimum after adding one separately. The two forms agree on this
  input. Thorn must preserve checked arithmetic even for losing terms.
- Nothing about parsing, row allocation, the solutions, inputs, output
  requirements or official build flags changed. The timed processes
  include startup, parsing and printing.

## What changes in the compiler

The [matcher](../../compiler/src/codegen/min_scan.rs) accepts a single
assignment per step on ordinary full-width integer lists:

```text
for j in range(n):
    y[j+1] = min(y[j] + K, x[j+1] + A, x[j] + B)
```

This is shorthand for nested binary minima in any order. A shared
weight may be factored outside a minimum. Weights are zero or literals
through 65,535; B can also select two such costs on equality or inequality
of an invariant indexed character and a character at j. No program names,
particular costs, alphabets or input dimensions are assumed.

The [existing loop guard](../../compiler/src/codegen/guarded.rs) proves
index arithmetic and bounds, ASCII on both strings when used, and
exclusive ownership of the destination. The rows must be distinct.
Only optimized hosted Linux x86-64 builds (GCC 12+ or Clang 16+) with
runtime AVX2 and at least 24 columns can run the [vector
prefix](../../compiler/src/codegen/min_scan.c). Other targets and
failed entry guards keep the prior path. This is not a new list layout.

1. Check both seeds and each block of eight new source entries before
   writing that block. Each must be in [0, 2³⁰). Every output is bounded
   by a source plus one weight. Even an extra step on that output or
   a ramp of eight steps fits signed 32 bits. In particular, distributing
   an addition over a minimum is safe *inside a proved block*.
2. For lanes i = 1…8, take the lesser of the two source terms and
   subtract i × K. This converts the recurrence to a running minimum:
   `y[i] - i*K = min(y[i-1] - (i-1)*K, bound[i] - i*K)` relative to
   the block start. Compute the inclusive minimum with shifts by 1, 2
   and 4 lanes, include the entering left value, then add the ramp back.
   Widen and store all eight results. Pass the last value to the next block.
3. Record the last completed loop index. At the first unproved block or
   partial tail, resume the original loop at the first untouched index,
   including its ordinary overflow behavior. A separate instrumented
   build counted 32,233,840 vector and 690,399 scalar updates on the
   large input. The two counts sum exactly to the original cell count.

## Results

Base `06499c108fecb51954eec33b667baea3cf3858bc`, Linux x86-64,
AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc 1.92.0. Release
`thorn build`, Rust edition 2021 `-C opt-level=3`, G++ `-O2 -std=c++17`.
One pinned CPU, fresh processes, one warm-up per arm then randomized
balanced rotations, checked outputs and peak RSS via `wait4`. Times are
medians. Ratios use median paired elapsed times (after divided by the
reference within each round) and 95% percentile intervals from 3,000
paired resamples.

| Block | Before ms | After ms | Rust ms | After / before | After / Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|---:|
| GCC, 48 | 57.923 | 29.331 | 46.314 | 0.505 [0.503, 0.508] | 0.633 [0.629, 0.636] | 48/48 |
| GCC, another 35 | 57.329 | 28.971 | 45.688 | 0.505 [0.504, 0.507] | 0.634 [0.632, 0.637] | 35/35 |
| Clang, same 48 | 58.870 | 26.528 | 46.314 | 0.451 [0.449, 0.452] | 0.571 [0.569, 0.575] | 48/48 |

Peak RSS stayed at 1,024 KiB for GCC and 1,152 KiB for Clang. Rust
used 1,296 KiB and C++ 1,792 KiB.

Primed builds (cached runtime, no cached executable) took **207.20 →
228.91 ms** with GCC. The median of 15 paired differences was **+17.63 ms**
[13.10, 27.87], less than the 28.59 ms saved per large run. Clang took
283.67 → 297.89 ms in 12 pairs, paired change **+19.46 ms** [0.57, 90.02].
These build intervals use 5,000 paired resamples. In these separate
blocks each new executable beat stock Rust in 12/12 runtime pairs.
The unstripped executable grew from 31,336 to 39,688 bytes with GCC
and from 30,856 to 43,304 with Clang.

### Controls and limitations

- In the 48-round block a Rust variant using the same fresh filled rows,
  signed 64-bit cells and checked factored additions took **53.323 ms**.
  A Rust AVX2 variant using the same prefix algebra, reusable 32-bit
  rows and an up-front length bound below 2²⁸ took **10.509 ms**.
  It does not need the general Thorn row and per-block range guards.
  Both still computed all the cells. These are diagnostic controls,
  not replacements for the stock peers.
- In the second block, disabling the new path with
  `-DTHORN_NO_MIN_SCAN` took 57.321 ms, close to the old 57.329 ms.
  Building the official Rust source with `-C target-cpu=native`
  took 45.994 ms. The GCC candidate won 35/35 against each.
- Alternate ASCII inputs, 18 rotations per shape with all outputs
  checked. Use independent random lowercase words unless marked.
  Widths below 24 stay scalar and still lose to stock Rust.

| Pairs | Rows × columns | GCC before ms | GCC after ms | Rust ms | Clang before ms | Clang after ms |
|---:|---|---:|---:|---:|---:|---:|
| 10,000 | 10 × 11 | 4.792 | 4.775 | 2.984 | 4.145 | 4.294 |
| 2,000 | 320 × 19 | 28.725 | 28.794 | 18.184 | 21.606 | 22.150 |
| 1,600 | 200 × 24 | 17.375 | 10.425 | 11.785 | 13.801 | 7.588 |
| 1,200 | 88 × 105 | 20.549 | 10.929 | 15.957 | 24.128 | 9.551 |
| 480 | 58 × 444 | 21.188 | 10.033 | 17.597 | 19.925 | 9.289 |
| 112 | 240 × 530 | 23.750 | 11.077 | 20.140 | 27.316 | 10.445 |
| 512 | 160 × 160, equal | 24.188 | 12.415 | 18.495 | 20.520 | 10.946 |
| 512 | 161 × 159, all a vs all b | 24.219 | 13.290 | 18.570 | 20.313 | 11.611 |

There is a small **Clang regression on short rows** even though they
stay scalar. Repeating the first two shapes with 64 rotations each,
Clang took 4.202 → 4.360 ms (ratio 1.037 [1.026, 1.048]) and 21.714 →
22.322 ms (1.027 [1.017, 1.034]). Relative to disabling the helper in
the new compiler the ratios were 1.033 and 1.026. Corresponding GCC
after / before ratios were 0.994 [0.986, 1.001] and 1.002 [0.997, 1.009].
This is a target-input tradeoff, not a change to the other 37 programs.

## Regression checks

- All 2,280 suite output checks passed: 38 tasks, four arms (old Thorn
  twice as a noise control, new Thorn, Rust), two small inputs plus a
  warm-up and 12 rounds on the large input. Require exact output here
  and allow the suite's trailing whitespace tolerance on other tasks.
  All 37 other generated C files in both v0 and v1 were byte-identical
  between versions, as were the corresponding GCC loadable images
  (objcopy binary without the GNU build ID).
- For the other 37, the geometric means of candidate / base medians
  were 1.0013 runtime, 1.0000 peak RSS and 0.9955 primed build time.
  Across all 38, paired ratios below one against stock Rust went from
  **30 to 31**. Only edit distance is an attributable new win. Even the
  count with intervals below one (27 to 29, 4,000 resamples) fluctuates:
  Roman numerals and primality entered and orders left on identical code.
- Repeated every off-target runtime or build point over +3%: RLE,
  Brackets, CSV, Bank, Text wrap, K-means, N-queens, Maze and Trie.
  In 36 runtime rounds, Bank went from 1.030 to 1.005. CSV went from
  1.051 to 1.060 [1.032, 1.081]. Both CSV executable pairs differed
  only in two temporary filename digits in the non-loaded ELF string
  table. The gap persisted on the original files, but **did not follow
  the bytes**. In 20 fresh copy sets (two copies of each version at
  randomized equal-length paths, four rotations each), the median ratio
  over sets was 1.000 [0.992, 1.007]. The original discrepancy is not
  evidence of a change in generated code. Its precise cause is unknown.
- In 12 more primed build rounds, Bank and K-means were the noisy
  outliers at 1.037 [0.955, 1.074] and 1.055 [1.023, 1.083].
  Another 24 pairs each yielded 0.987 [0.941, 1.014] for Bank and
  1.031 [0.988, 1.089] for K-means. On K-means the second baseline build
  itself measured 1.035 versus the first; candidate / second baseline
  was 0.992. This does not establish a build regression or rule one out.
- An independent Python integer oracle checked 1,200 weighted scans per
  build, including 23/24/25 columns, signed extremes, partial prefixes,
  aliases, Unicode, negative indices and empty loops. Another 74 overflow
  and bounds cases per build reproduced the same diagnostics and status
  101. Eleven configurations: before/after × GCC/Clang × v0/v1, plus
  candidate GCC with the path disabled, unsigned char and sanitizers.
- Clang matched 228 before/after fixture outputs; only edit distance
  changed its normalized image. All nine previously optimized tasks
  (11, 22, 23, 26, 30, 31, 33, 35 and 37) still beat repository Rust
  by paired median on GCC here.
- Formatting, strict workspace Clippy, 218 workspace tests, both release
  golden runs (ASan + UBSan, UBSan alone, each with float-cast-overflow),
  and the pinned-seed three-stage bootstrap passed. The second-stage
  compiler also passed both new run and panic fixtures plus all three
  official cases in v0 and v1.
- Independent review reproduced 152 generated C hashes and 114 GCC image
  hashes and checked 456 outputs. Another Python oracle checked 5,120
  weighted rows in eight builds. Separately, 116 normal cases and 159
  expected failures matched across eight builds with same-string
  comparisons and factored weights. Both GCC and Clang were exercised
  with the CPU check forced false and with optimization off. No physical
  non-AVX2 system, Windows or macOS was timed here.

## Reproduce

Use the [two-checkout setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the base above. SHA-256 of `bench/tasks-phase4/25-edit-distance/tests/3.in`:
`f458eaffeab827d35d9d8d908720c58203aaf137ea0a38cd254815ce1294f39e`.

```sh
compare -t 25 --rounds 48 --build-rounds 15 --seed 250011 --json edit.json
THORN_CC=clang compare -t 25 --rounds 48 --build-rounds 12 --seed 250042 --json clang.json
compare --rounds 12 --build-rounds 3 --seed 250034 --json suite.json
```

These test the effect, not the exact schedule or private diagnostic arms.
For the first block rotate GCC after, GCC before, Rust, Clang before,
Clang after, C++, matched Rust and tuned Rust. In the second, rotate GCC
after, GCC before, Rust, GCC disabled and native-target Rust with seed
250012. For the alternate inputs use Python `random.Random(250200 + i)`
for row i of the table (zero-based), drawing each word left to right
with `choices` on the lowercase alphabet. For equal words reuse the first.
