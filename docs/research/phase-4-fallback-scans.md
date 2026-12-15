# Pattern count: cache checked ASCII fallback transitions

On the unchanged [Pattern count program](../../bench/tasks-phase4/35-kmp),
Thorn went from **124.46 to 24.67 ms** with GCC. The repository's Rust
program took **92.73 ms**. This is a win against that program, **not**
a general lead over Rust: manually caching transitions in Rust essentially
tied Thorn. The changed program took longer to build and still used more
memory than Rust.

## Same task, fewer repeated decisions

The [large input generator](../../bench/scorecard/src/inputs.rs) makes a
million letters from `abc` and 24 patterns, alternating substrings of the
text with generated strings. The Thorn, Rust and C++ programs all build
one failure table per pattern, follow its links on mismatch and resume at
the longest proper border after a match. They count overlapping matches.
Thorn compares characters, Rust and C++ compare bytes. On these inputs
the units coincide; the programs still differ in I/O and storage.

An independent Python walk checked every failure entry against proper
prefixes and suffixes, then every occurrence against a search restarting
one character after each hit. The large case has:

- 287 pattern characters, 77 table-building fallbacks and 7,569,673
  logical search fallbacks over 24,000,000 character steps;
- 83,230 matches, 37,155 resuming at a nonzero state;
- 84.2% of steps starting at state zero or one.

Instrumented stock Rust and before/after generated C agreed with the
oracle on the post-state, match bit and character width at every step
of all three fixtures. The new trace expands skipped leading misses,
checking that each skipped byte differs from the first key byte. Only
35 of 24 million steps are skipped by the leading search. These
are **logical** transitions, not a claim that both machines executed
identical branches. Trace instrumentation was absent from timed builds.

## How the compiler uses that structure

[The hosted C backend](../../compiler/src/codegen/ascii_scan.rs) looks
inside an existing stable ASCII scan for a specific, side-effect-free
fallback and advance:

```text
while j > 0 && ch != key[j]: j = back[j-1]
if ch == key[j]:
    j += 1
    if j == stop: <scalar action>
```

The operands of each character comparison can be reversed. The fallback
list must be private narrow storage, not a row projection. The state and bound must
be distinct, non-inout locals. The action can change the state but not
the bound or the table. Extra writes, different subscripts or a different
guard reject this lowering. No benchmark identifiers, alphabet subset,
expected answers, compiler flags or language features were added.

For at least 1,024 bytes and a nonempty key, leading misses at state zero
can change only the character binding. Find the first possible match
with a length-bounded `memchr`, retaining the last binding on all-miss
input. Only subtract pointers where the length fits `ptrdiff_t`.

When the stop exceeds one, cache up to eight nonterminal transitions
for each ASCII byte in a 512-byte local array. At zero a match gives
one and a miss gives zero. At increasing depth a match advances one;
a miss copies the same byte's transition at the fallback state. Stop
before an out-of-range lookup, a nondecreasing or negative edge, or any
advance that could trigger the action. Thus each result fits four bits,
shifts stay in 0–28, and a cached step cannot skip an observable action.

Outside this proved prefix the original checked loop still runs. If it
exits with a positive state, its last comparison already proved a match.
Otherwise perform the checked comparison, including negative indexing.
A successful lookup proves the increment fits the signed state. Use
the original action, including its checked operations and source lines.
Unicode takes the old character path. Breakpoint and freestanding
builds do not use this optimization.

## Measurements

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc 1.92.0;
base `70fe82b38ca29ac46024a08aedbdc216bfb248e9`. Stock release Thorn,
default `thorn build`; unchanged Rust at `-C opt-level=3` and C++
at `-O3 -std=c++17`. Fresh process per sample, one pinned CPU, same
input and output files, randomized balanced rotations, one warm-up per
arm. Wall time includes process startup, input and output; peak RSS
uses `wait4`. Every timed output was checked. Brackets are percentile
95% intervals from resampling paired time ratios (3,000 resamples).

| Focused comparison | Stock Thorn | Changed Thorn | Stock Rust | Changed / Rust | Faster pairs |
|---|---:|---:|---:|---:|---:|
| GCC (48) | 124.464 ms | 24.667 ms | 92.730 ms | 0.267 [0.265, 0.268] | 48/48 |
| Clang (24) | 113.108 ms | 25.050 ms | 92.585 ms | 0.268 [0.266, 0.272] | 24/24 |

GCC time relative to baseline was 0.199 [0.198, 0.200]; Clang was
0.221 [0.219, 0.222]. Peak program RSS was unchanged: 2,560 KiB
on GCC and 2,688 KiB on Clang, against 1,932 KiB for Rust. In twelve
primed builds per arm (runtime cached, executable not cached), GCC
medians rose **189.53 → 220.60 ms**, Clang **211.33 → 228.76 ms**.
Builds were noisy, including three GCC candidate samples above 400 ms.
In those separate four-way blocks the execution win over Rust repeated
36/36 on GCC and 24/24 on Clang.

Same GCC block: G++ 88.736 ms, native-target Rust 95.610 ms. In two
additional **unshipped** Rust controls, keep the same source and insert
the eight-state cache before the original fallback. One used 128 slots
and ASCII guards (24.784 ms; Thorn/control 1.001 [0.998, 1.007]), the
other used 256 slots and arbitrary byte keys without those guards
(24.485 ms; 1.015 [1.010, 1.021]). Neither manually skipped leading
misses. The advantage is in doing this automatically, not a speed
limit on what Rust can do.

## Different inputs

These are supplemental controls, not extra suite wins. Sixteen paired
GCC rounds per input with overlapping counts checked independently.
Patterns repeat as listed, ranges inclusive. Random rows use Python
`Random(351655).choices` in order: 26 letters then two, drawing text
then patterns for each, then the short-pattern text.

| Text / patterns | Before ms | After ms | Rust ms |
|---|---:|---:|---:|
| 150k random lowercase, lengths 5–16 | 3.030 | 2.320 | 2.876 |
| 150k random binary alphabet, lengths 5–16 | 10.833 | 2.618 | 8.326 |
| 150k alternating ab, same prefix lengths 5–16 | 6.567 | 4.299 | 2.984 |
| 150k a, lengths 5–16 of a | 7.948 | 5.346 | 3.843 |
| 150k a, lengths 12–23 of a ending in b | 6.506 | 5.866 | 4.427 |
| 150k binary alphabet, a/b/ab/ba/aa/bb twice | 11.828 | 10.437 | 8.012 |
| 200k b, lengths 3–18 of a | 2.841 | 0.773 | 3.626 |
| Same, last letter a | 3.110 | 0.770 | 3.604 |
| Same, only byte 1,000 is a (zero-based) | 3.458 | 3.649 | 3.738 |
| 200k a, lengths 24, 32+b, 10, 128+c of a, four cycles | 12.242 | 9.476 | 6.697 |
| 66,500 repeats of abc, 1–16 repeats as patterns | 10.245 | 6.254 | 4.657 |

An earlier version regressed all-miss and deep repetitive inputs.
Leading-miss skipping and avoiding a redundant checked lookup addressed
both. The single early occurrence of the first pattern byte is a
real counterexample: after that byte most of the text still runs through
the table. Two 64-pair repeats took 3.345 → 3.558 ms and 3.315 → 3.564
ms (6.7% and 7.2% slower by paired median, about tied with Rust).
Rust still leads on deep and frequent terminal matches.

## Verification and limits

- All 2,280 comparisons passed in the 38-program screen: small,
  medium, large warm-up and twelve large samples on each of two Thorn
  versions, a duplicate baseline control and repository Rust. The
  harness allowed trailing whitespace outside Pattern count. Thorn had
  lower individual median times than Rust on 27 programs before and
  28 after. By median paired ratio it was 26 → 28, but matrix multiply
  crossed on unchanged code with an interval spanning parity. Only
  Pattern count changed. This isn't a count of decisive wins.
- For the other 37, both v0 and v1 emitted C and the GCC and Clang
  program images (GNU objcopy binary output without the build-ID note)
  were identical before/after. Geometric means of ratios of individual
  medians were 1.00462 for wall time, 0.99997 for peak RSS and 0.99445
  for primed build time (three builds per arm). We retested every
  non-target with a point estimate over +3% in any paired metric:
  FizzBuzz, Reverse words, Collatz, Grades, Text wrap, N-body,
  K-means and MST. None showed a confirmed >3% slowdown over 36
  runs and 12 builds per arm. This cannot exclude smaller effects.
- [Recognition tests](../../compiler/tests/ascii_scan.rs) cover v0 and
  v1. [Executable fixtures](../../tests/run/fallback_scan.th) include
  non-prefix tables, short, wide and invalid edges, nonzero and negative
  initial states, overlap, Unicode and threshold boundaries. A
  [checked failure](../../tests/panic/fallback_scan.th) still reports
  the actual fallback access, not table preparation.
- Outside the repository, 486 dynamic cases including 167 expected
  failures, 33 valid inputs and 12 malformed inputs per compiler and
  mode gave 2,124 identical before/after results (exit, stdout, stderr).
  The Python oracle checked valid counts and expected runtime failures;
  82 cases also passed under the debug allocator with ASan and UBSan.
  Unicode checks included embedded NUL, combining marks and four-byte
  characters. Invalid byte sequences and empty patterns are not a
  cross-language contract: Rust's UTF-8 input check, for example, can
  reject input that Thorn accepts.
- Formatting, strict workspace Clippy, 215 workspace tests and the
  golden suite under GCC ASan+UBSan (leak detection off) and separately
  UBSan passed. The pinned standalone bootstrap reproduced identical C
  and CLI hashes for stages 1–3. Stage 2 passed the new run and panic
  fixtures plus all three official inputs in v0 and v1. The standalone
  compiler does not itself gain this optimization.
- Independent review regenerated the large inputs, checked generated
  code and native image parity, ran extra recognition, oracle and
  failure cases and reproduced the stock-Rust win in 16/16 pairs.
  This is Linux evidence, not a Windows, macOS, browser or hardware
  timing claim.

## Reproduce

Follow the [repository scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
in two checkouts using the base above and this change. SHA-256 of
`bench/tasks-phase4/35-kmp/tests/3.in`:
`6f2fce7345d9e1f092e204137b8e090dea804f8d9448bb87937ec424cd6e3a28`.

```sh
compare -t 35 --rounds 48 --build-rounds 12 --seed 35305 --json focus.json
THORN_CC=clang compare -t 35 --rounds 24 --build-rounds 12 --seed 35306 --json clang.json
compare --rounds 12 --build-rounds 3 --seed 35735 --json suite.json
```

This recreates the comparison, not the extra controls or exact
rotations: the scorecard uses its own compiler order and C++ flags.
