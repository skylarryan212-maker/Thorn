# Big numbers: bounded carries for integer sequences

The unchanged [Big numbers program](../../bench/tasks-phase4/31-bigint)
ran in **55.82 ms, down from 96.03 ms** on this Linux/GCC host. The
repository's optimized Rust program took **68.88 ms**. Peak program RSS stayed
at **640 KiB**, versus Rust at 1,044 KiB. A primed build cost about 26 ms
more here. Only this program changed its generated C or GCC image in
the 38-program screen. Manually changing Rust's arithmetic can still beat
this result.

## Work and baseline

Each program uses little-endian base-10⁹ digits in 64-bit slots. The
official large input asks for two Fibonacci numbers, two factorials
and two powers. Counting limb widths independently with arbitrary-precision
integers gives **10,463,572** per-digit additions and **21,938,996**
per-digit multiply steps, not counting the extra high digits appended
after a carry. The six printed lengths and sums agreed. Fibonacci's first
operand never has more digits than its second, so Rust's early exit never
skips a digit. There are 696 positions where it zero-extends the first
operand, just as Thorn reads a missing digit as zero.

The programs do differ: Rust uses unsigned arithmetic, reuses a vector
and parses the power base once. Thorn uses checked signed arithmetic,
creates a fresh list for a sum, and the source parses that base each
iteration. In 30 preliminary rounds Thorn took 95.49 ms versus Rust at
68.69. Adapting Rust to the fresh vector and repeated parse took 74.11 ms.
Fresh allocation alone was not the explanation. Splitting the unchanged
queries into groups located most of the gap in Fibonacci.

## What the compiler does

[The typed matcher](../../compiler/src/codegen/carry.rs) recognizes a
unit-step loop starting at zero with three statements: form a sum, store
its remainder, and assign its floor quotient to the incoming carry.
The radix must have the same side-effect-free value in both uses.
The matcher excludes special list layouts, in-place parameters, breakpoint,
library, non-hosted and no-allocation builds. It tests no names, task
numbers, input sizes or benchmark constants.

- **[Two-list sum](../../compiler/src/codegen/carry.c).** For a fresh
  result and incoming carry 0 or 1, find the common prefix with both digits
  in [0, B) and 2 ≤ B ≤ 2⁶². Never read beyond the range or either list.
  Allocate once at the ordinary final capacity of that prefix. The sum
  cannot exceed 2(B−1)+1, so signed addition fits; one comparison gives
  the quotient and one conditional subtraction gives the remainder.
- **[In-place scaling](../../compiler/src/codegen/carry_product.c).**
  Require an unshared list, a range within that list, 0 < factor ≤ B,
  B ≥ 2, 0 ≤ carry < factor, and B × factor representable in signed
  64 bits. While each digit is in [0, B), split the product before
  adding the carry. The division no longer depends on the previous
  iteration's result. Its remainder plus the incoming carry is below 2B,
  so correct the quotient and remainder by at most one. The exact sum
  stays below B × factor and the outgoing carry stays below the factor.

Both paths preserve the final loop index and intermediate sum. The
first unproved iteration and the rest run through the existing loop,
including signed floor division, checked indexing, overflow and
copy-on-write behavior. No language rule, benchmark source, fixture,
runtime header or build option changed.

## Measurements

Baseline `39eeef469ef871dc7bf8fb6a8e3dc868f02cc2bf`. Timed implementation
and tests, before this report: commit `1baab2e5bbed6cf2bfc22371e31773dd7b35179e`,
tree `c34adb5274758b0e45c08f74c32d57fd4522604e`.
Linux x86-64, AMD EPYC 9V74, GCC 14.2 or Clang 19, stock `thorn build`;
Rust 1.92.0 (`--edition 2021 -C opt-level=3`). A native parent timed
fork/exec through wait4, including startup and I/O. Builds used CPUs 5–8,
runs CPU 8. One warm-up followed by shuffled balanced rotations of before,
the identical before executable again, after, and Rust. Times are medians
in ms on the official large input.

| Block | Rounds | Before | After | Rust | After faster than Rust |
|---|---:|---:|---:|---:|---:|
| GCC focus | 40 | 96.033 | 55.824 | 68.876 | 40/40 |
| GCC full suite | 12 | 97.114 | 56.173 | 69.056 | 11/12 |
| Clang focus | 32 | 133.942 | 55.189 | 69.144 | 32/32 |

Paired after/Rust ratio medians: GCC 0.8067 (95% interval 0.8031–0.8116)
and Clang 0.8011 (0.7932–0.8064). Baseline/repeat ratios were 1.0058
(0.9989–1.0138) and 0.9990 (0.9926–1.0080). These are descriptive paired
bootstrap intervals, 3,000 resamples, not adjusted for selection.
Clang peak RSS stayed 768 KiB. Primed builds with separate runtime caches
and the executable cache cleared before each build rose from 259.34 to
285.52 ms for GCC (12 rounds), 293.53 to 306.13 ms for Clang (9 rounds).
With a fresh runtime cache too, six GCC rounds gave 1,201.52 → 1,234.22 ms;
the duplicate baseline took 1,181.07 ms. Build noise was substantial;
no build speedup claimed.

**Which queries improved?** Separate 20-round blocks retaining the
official queries in each group gave:

| Group | Before | After | Rust |
|---|---:|---:|---:|
| Fibonacci | 53.189 | 18.181 | 26.277 |
| Factorial | 9.146 | 7.926 | 9.296 |
| Power | 38.052 | 34.089 | 37.126 |

These medians from separate processes should not be added. An earlier
compiler with just the addition path took 61.950 ms on the complete
fixture (24 rounds), versus 95.778 before and 68.934 for Rust.

## Fairness and limits

In a separate 33-round block all 11 variants reproduced all three
official outputs exactly. GCC Thorn took 56.438 ms (Clang 56.259),
against Rust 69.765 and C++ 70.806 (`g++ -O2 -std=c++17`).
It beat both in 33/33 rounds. Rust with fresh lists and reparsing took
76.066 ms, or 142.839 ms with signed Euclidean division and overflow
checks. These are context, not alternate official baselines.

**Specialized Rust still has room to win.** Replacing just the addition
division with a carry comparison in Rust took 60.060 ms. Also splitting
the product and assuming normalized digits throughout took **49.277 ms**
in place, or **51.254 ms** with a fresh pre-sized vector and repeated
parsing. Thorn won only 3/33 and 4/33 respectively against those two
variants.

A 36-round follow-up kept signed storage, fresh result vectors and
repeated parsing in a hand-written Rust control, added the digit guards
and used checked arithmetic for unproved suffixes. Thorn took 55.068 ms
versus 66.042 for that control (36/36) and 68.718 for stock Rust (35/36).
Assuming normalized input and reusing storage still won in Rust at
48.280 ms (Thorn 0/36). These figures describe these implementations
and inputs, not a general language ranking.

## Regression checks

- 2,280 output checks passed (38 programs × 4 arms × two small cases,
  a large warm-up and 12 timed runs, allowing trailing whitespace).
  The other 37 had identical v0 and v1 C and identical GCC loadable
  images (`objcopy -R .note.gnu.build-id -O binary`). Their after/before
  geometric means of per-program medians: runtime 0.99788, peak RSS
  1.00002, primed build 1.00343. Retested the 13 noisy rows where an
  initial after/before paired estimate exceeded 1.03, or a baseline
  repeat interval fell outside 0.97–1.03. With 28 runs and 12 primed
  builds each, their geometric means were 1.00154, 1.00007 and 0.99519.
  Only Primes, Grades and Knapsack still had paired build estimates
  above 1.03, all with intervals including 1. Against the duplicate
  baseline their build estimates were 0.973, 1.000 and 1.002. No
  other-task regression was confirmed; this cannot rule out small ones.
- For each of the 38 official programs count a win when the median of
  the 12 paired Thorn/Rust wall-time ratios is strictly below 1. That
  count went from 25 to 26; comparing the two wall-time medians per
  task gave the same counts. This is an implementation score, not proof
  that every pair (notably Shortest path and JSON) does equivalent work.
  Requiring the entire 95% paired interval below one gave 24 → 23
  (4,000 resamples): two unchanged programs crossed that threshold
  in the opposite direction to Big numbers. Four candidate intervals crossed one, so
  this does not establish 26 repeatable wins. In separate 48-round rechecks
  of those four, the paired intervals were 0.9764–1.0315 for Brackets,
  0.9488–0.9903 for Orders, 0.9222–0.9797 for Matrix multiplication,
  and 0.9588–0.9754 for Primality. Brackets remains unresolved; these
  rechecks do not replace rows in the original screen.
  Separate 32-round
  checks against Rust gave Spiral 31 wins, N-body 29, Stack Machine 27,
  and Trie 31 with the unchanged programs.
- All 211 workspace tests, formatting and strict workspace Clippy passed.
  Golden tests also passed with GCC AddressSanitizer + UndefinedBehaviorSanitizer
  and with UBSan alone (float-cast overflow included, ASan leak detection
  disabled). In each language mode, 2,888 valid rows were checked against a
  Python integer oracle, including final locals, prior copies and signed tails;
  44 separate panic rows matched the baseline's stdout, stderr and exit status.
  These checks included GCC, Clang, the debug allocator and sanitizer builds.
  Independent review checked another 2,879 valid rows against a Python
  oracle in both modes (including aliases, range bounds and near-limit
  values) and replayed all 160 executable and 120 GCC/Clang image hashes
  from the suite and two focus blocks.
- The separate pinned-seed bootstrap gave identical C and executable bytes
  at stages 1–3. In both v0 and v1, stage 2 compiled and passed the new
  output fixture, four panic fixtures and three official Big numbers cases.
  This is a targeted compatibility check. The standalone compiler itself did
  not gain this optimization, and this was not a full bootstrap, browser or
  cross-platform verification run.

## Reproduce

Use the [same setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the baseline above and this change in separate directories.
Large fixture SHA-256:
`2d3b3f4267a2f3d6cc6e698a1ea66839ae76772998453fa5459acfd4f5954584`.

```sh
compare -t 31 --rounds 40 --build-rounds 12 --seed 188136 --json focus.json
compare --rounds 12 --build-rounds 6 --seed 188105 --json suite.json
THORN_CC=clang compare -t 31 --rounds 32 --build-rounds 9 --seed 188136 --json clang.json
```

These independently check the effect rather than reproduce the exact
rotation schedule. For the controls, copy `sol.rs` outside the corpus.
For a fresh sum iterate to the greater length, append the reduced digits
to a new vector and move the previous second vector to the first; parse
the base inside the power loop. For normalized addition use
`c = u64::from(v >= BASE)`, then store `v - c*BASE`. For scaling, with
`p = digit*m` and `lo = p%BASE + carry`, store
`lo - bit*BASE` and set `carry = p/BASE + bit` where
`bit = u64::from(lo >= BASE)`. These last two identities depend on the
input bounds or the guards above. To retain checks, use signed digits
and only apply those identities over the validated prefix. Follow with
ordinary checked arithmetic and Euclidean division on the positive radix
for the rest. Use `rustc --edition 2021 -C opt-level=3` in each case;
for the signed, non-specialized control also enable `-C overflow-checks=yes`.
