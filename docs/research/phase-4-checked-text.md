# Checked text construction, lookup and sliced scans

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Base `502c19acf05131b7c2b96aa93f7affcf2b89f006`. Code and fixtures
tree `8c4c4dd166c7dd71da796fea959325587ea7cb2d` before this note.
No changes to any official program, expected output, flags, language
semantics, or the runtime ABI.

## What changed

[Three compiler paths](../../compiler/src/codegen/checked_text.rs)
remove repeated work without changing the algorithm:

1. For a fresh interpolation with two or more plain unformatted text
   fields, keep the existing left-to-right evaluation and checked total
   byte count. Allocate that many bytes plus the terminator and copy
   directly into the fresh result. The held pieces cannot point into
   the new destination. This removes repeated builder calls and reserve
   checks, **not** the cost of copying growing trees.
2. A tiny accessor of the form `i < xs.len ? xs[i] : "default"`, where
   `xs` is a global list of text, can borrow its answer for an immediate
   equality or membership test against a short, nonempty ASCII literal.
   Evaluate its integer argument exactly once before reading the list.
   Require the same list and index, no captures, reference parameters or
   additional statements. Keep the checked getter, including the original
   source line and negative-index rules. Only the Boolean escapes.
3. In a closed scan of an immutable local string with a two-bound slice,
   use the [existing Unicode walk proof](../../compiler/src/codegen/unicode_view.rs)
   to compute length and ASCII eligibility once in the ordinary branch.
   For ASCII, keep checked indexing and the existing slice clipping, and
   reuse an immortal character for one-byte slices. Retain larger whole
   strings or copy partial slices. Other text keeps the normal accessors
   or the existing validated Unicode cursor. In particular, do not treat
   short strings or malformed input as known ASCII.

These paths use the existing private-string restrictions, excluding the
special word-list layout, no-allocation code, tasks, C libraries, debugger
breakpoints and RV64IM. Arithmetic, division errors and parse order are
unchanged.

## How the programs differ

[Expression trees](../../bench/tasks/18-expr-eval) has 5,000 large-input
expressions, 928 reporting division by zero. A separate Python
precedence parser reproduced every prefix and value. It counted 92,835
tokens, 40,066 literals, 5,591 unary and 35,066 binary nodes.

- Thorn builds a token list and combines text while evaluating both
  children. It reaches all 80,723 nodes, skipping an operation if a child
  has failed or the divisor is zero. Binary and unary results contain
  1,987,434 logical bytes in total (1,778,558 bytes of child text) for
  265,077 final prefix bytes. These are logical sizes, not hardware traffic.
- Rust parses into a boxed tree, writes it through a formatter and stops
  evaluating a subtree at the first error. It evaluates 62,435 nodes but
  still displays them all. C++ uses separately allocated nodes, visits both
  children for evaluation and appends into one output string.

Counters inserted in separate, untimed builds confirmed the visits and
display counts. Both Thorn versions made 126,379 token lookups. Their
postorder streams of intermediate prefix strings agreed byte for byte
with the parser (2,028,091 bytes including LF separators). Calls to
`str_alloc` fell from 83,997 to 54,697, `retain_str` from 168,669 to
41,364 and `release_str` from 530,683 to 368,182. These count calls
including no-ops on immortal values, not physical heap operations.

Private stage controls, 36 rounds each on the baseline (median ms):

| Work retained | GCC Thorn | Rust |
|---|---:|---:|
| Input and line traversal | 0.848 | 1.117 |
| Token list only | 2.940 | n/a |
| Parse, no prefix or evaluation | 5.798 | 3.828 |
| Parse and evaluate, no prefix | 6.681 | 4.187 |
| Parse and construct prefix, no evaluation | 7.514 | 6.387 |
| Full workload | 8.720 | 7.119 |

These are separate reduced programs, **not additive timings**. Thorn prints
small observable results in reduced cases (length, token count, final
position, value, or prefix with a dummy value). Rust uses `black_box`
when it does not print. Code generation and output traffic differ.

## Official input

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7 and rustc
1.92.0. Whole-process median wall time (ms), including startup and
file-backed I/O. Ratios are medians of within-round ratios, not quotients
of the displayed medians. Intervals are descriptive 95% percentiles of
4,000 paired bootstrap resamples, not adjusted for selection.

| 96 rounds | Before | After | Rust | After/before | After/Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|---:|
| CPU 8 GCC | 8.652 | 6.571 | 7.137 | 0.7644 [0.7532, 0.7685] | 0.9282 [0.9209, 0.9350] | 89 |
| CPU 8 Clang | 7.866 | 6.718 | 7.137 | 0.8596 [0.8506, 0.8655] | 0.9472 [0.9371, 0.9583] | 86 |
| CPU 7 GCC | 8.583 | 6.529 | 6.962 | 0.7639 [0.7567, 0.7691] | 0.9372 [0.9280, 0.9411] | 91 |
| CPU 7 Clang | 7.778 | 6.700 | 6.962 | 0.8598 [0.8551, 0.8663] | 0.9555 [0.9491, 0.9609] | 84 |

CPU 8 C++ took 7.030 ms. Median peak RSS (`wait4`) stayed at 768 KiB
with GCC and 896 KiB with Clang, versus 1,168 KiB for Rust and 2,176 KiB
for C++. Executable text (`size`) grew by 288 bytes under GCC and shrank
by 16 under Clang.

## Stronger controls

**Tuned Rust still wins.** In a separate 60-round comparison GCC Thorn
went from 8.507 to 6.494 ms, versus repository Rust 6.982, Rust with
overflow checks 6.934 and C++ 6.995. Two private algorithm controls:

- Rust with Thorn's eager order, token vector and per-node prefix strings
  took **4.895 ms**. It borrows input spans for tokens and leaves, checks
  arithmetic, and gives combined strings exact initial capacity.
- A matched design in both languages scans directly into an indexed
  node array, short-circuits evaluation and appends to one output string
  per line. Rust took **5.038 ms**, v1 Thorn 6.732 before and 6.759 after
  (identical Thorn executables). Rust uses byte opcodes and byte scanning;
  Thorn uses text operators and checked character reads.

With CPU-native options on both sides (60 rounds), GCC Thorn went
from 7.887 to 6.095 ms and Clang Thorn from 7.848 to 6.822 ms, versus
native Rust 7.002. These options were not used for the official comparison.

| Additional inputs, CPU 7, 24 rounds | GCC before | GCC after | Clang before | Clang after | Rust | C++ |
|---|---:|---:|---:|---:|---:|---:|
| Long sums | 11.125 | 7.776 | 9.643 | 8.278 | 9.039 | 7.559 |
| One number per line | 4.259 | 3.627 | 3.810 | 3.490 | 3.022 | 4.255 |
| Early division by zero | 11.215 | 9.161 | 9.573 | 8.409 | 8.027 | 8.542 |
| Mixed nested expressions | 12.484 | 10.506 | 10.638 | 9.501 | 9.656 | 9.941 |

All 16 builds checked against the parser on these 36,200 additional
expressions matched. Both Thorn builds improved on each distribution,
but stock Rust still led GCC on three. Neither the recorded language
ranking nor exact gains should be extrapolated to all expression trees.

## Builds and regression screen

A primed build keeps the compiled runtime but starts without an executable
cache hit. A cold build starts with an empty Thorn cache. The first build
in each group is excluded.

| Builds, ms | Pairs | Before | After | Paired after/before |
|---|---:|---:|---:|---:|
| GCC primed | 24 | 379.946 | 399.633 | 1.0657 [0.9904, 1.0893] |
| Clang primed | 24 | 308.924 | 309.822 | 1.0127 [0.9821, 1.0340] |
| GCC cold | 6 | 1251.175 | 1218.943 | 0.9972 [0.9231, 1.0182] |
| Clang cold | 6 | 956.090 | 1000.305 | 1.0576 [1.0297, 1.1169] |
| GCC primed, CPU 8 | 24 | 365.822 | 387.321 | 1.0555 [1.0297, 1.0749] |
| Clang primed, CPU 8 | 24 | 296.208 | 311.020 | 1.0441 [1.0270, 1.0733] |
| Clang cold, CPU 8 | 14 | 944.416 | 980.257 | 1.0235 [0.9930, 1.0816] |

This trades compile time for runtime. Median primed cost rose by
19.69 ms with GCC in the first block. A separate CPU-pinned block
showed increases of 21.50 ms with GCC and 14.81 ms with Clang. Cold
Clang was slower in all six initial pairs (+44.22 ms by medians) and
10 of 14 repeat pairs; the latter interval straddles parity.

For 38 programs, GCC baseline, duplicate baseline, candidate and Rust
passed 2,280 output checks: two small inputs, one warm-up and 12 timed
large runs each. Clang passed 228 more (two Thorn versions, three inputs).
These checks strip trailing whitespace as in the scorecard. All 228
before/after output pairs also matched byte for byte; the large Reverse
words and Caesar fixtures differed from both versions only by trailing
whitespace. Only #18 changed in generated C for either dialect and in v0 loaded images
with GCC and Clang (`objcopy -R .note.gnu.build-id -O binary`). Across the
other 37, geometric means of after/before medians were 0.998392 for time,
1.000009 for RSS and 1.002514 for primed builds. A duplicate baseline
gave 1.000297, 1.000013 and 0.996189.

In the suite, GCC #18 took 8.668 → 6.688 ms vs Rust 7.092. Both the
separate and paired median counts ahead of Rust moved from 35 to 36/38.
The number with paired upper bound below parity moved from 32 (33 in the
duplicate baseline) to 34: Orders also crossed that line without a code
change. Roman and Matmul still overlap parity. JSON and Shortest Path
remain behind. The whole-suite geometric mean of median runtimes relative
to Rust moved from 0.75685 (duplicate 0.75724) to 0.75053. This is one
targeted workload gain, not evidence of general superiority.

A >3% increase by either paired median or ratio of medians triggered
retests: two runtime and 13 primed-build flags, none for RSS. These 15
programs got 36 runtime pairs and 12 build pairs including a duplicate
baseline. We repeated any metric still or newly flagged in that round,
pinning both builds and runtime to CPU 8:

- 28 build pairs each for Spiral, Word frequency, Log analyzer, JSON,
  Edit distance, Orders and LRU. Paired medians were 0.9813–1.0171.
  Orders, initially 1.1247 and then 1.0676, fell to 0.9813 [0.9592, 1.0220].
- 72 runtime pairs each for Spiral, CSV report and Maze. Paired medians
  were 0.9971, 1.0000 and 1.0111; all three intervals included parity.

No confirmed >3% non-target regression. This is not a guarantee:
the upper bound on the LRU build repeat was 1.0454.

## Verification

The compiler [guard tests](../../compiler/tests/checked_text.rs) check
eligibility and conservative fallbacks in both dialects. The
[run fixture](../../tests/run/checked_text.th) covers Unicode, embedded
NULs, snapshots, empty fields, clipped bounds and an argument that
mutates the global before the lookup. Two panic fixtures check negative
index failures, including the most negative integer.

A separate text oracle checked 1,111 rows containing short and long
strings, Unicode, embedded NULs and extreme bounds. In both dialects,
before/after builds with GCC, Clang and GCC ASan/UBSan plus the debug
allocator all matched Python's 384,988 result bytes. On 11 malformed
inputs, exit status, output and diagnostics matched the baseline.
LeakSanitizer was unavailable in this environment; those sanitizer runs
used `ASAN_OPTIONS=detect_leaks=0`. Runtime debug allocation checks
remained enabled.

The independent reviewer rebuilt both compilers byte for byte and
reproduced the expression counts using a separate parser. See the
associated PR for full workspace, sanitizer and pinned-seed bootstrap
results. These timings do not cover native Windows or macOS.

## Reproduce

Follow the [clean checkouts and scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the base above. Large-input SHA-256:
`23c74477b7d439b8604df5c3f472b737539dedf570ba7d4f38998418f5d0a34a`.

```sh
compare -t 18 --rounds 96 --build-rounds 24 --seed 1851 --json expr.json
THORN_CC=clang compare -t 18 --rounds 96 --build-rounds 24 --seed 1853 --json clang.json
compare --rounds 12 --build-rounds 6 --seed 18080 --json suite.json
```

The repository scorecard uses its own order and includes C++. For the
reported runs use `thorn build`, `rustc --edition 2021 -C opt-level=3` and
`g++ -O2 -std=c++17`, and the scorecard child timer (before spawn to
`wait4`). Check outputs outside timing. Use Python `random.Random(seed)`
to shuffle each group for a warm-up, then repeatedly shuffle that list
and shuffle its cyclic rotations. Bootstrap with fresh seed 8028 for
each interval. CPU 8 for runtime unless noted; builds unpinned unless
specified.

- Focus: seeds 1851 and 1853 (CPU 7), GCC before/after, Clang before/after,
  Rust, C++. Controls 1852: GCC before/after, Rust, C++, native Rust,
  checked Rust, eager Rust, then indexed Rust and indexed Thorn before/after.
- Builds: seed 18218 primed and 18318 cold, GCC before/after then Clang
  before/after. Repeat on CPU 8 with
  seed 18518 primed, 18618 Clang cold only.
- Suite: 18080 plus task number, GCC baseline, duplicate baseline,
  candidate, then add Rust for timings with the same generator. Clang
  18180 plus task number. Initial retest 18400 plus task number, the
  three GCC variants. Repeat pairs use 18700 plus task number for builds
  and 18800 plus task number for runtime, both on CPU 8.

Native seed 1854 uses `-march=native` for GCC before/after and Clang
before/after followed by `-C target-cpu=native` Rust and standard Rust.
Additional inputs (seeds 1844, 1841, 1843, 1840; same order as focus)
use LF separators without a final LF. Python generator:

```python
import random
r = random.Random(181902)
def expression(n):
    if n == 1:
        return "-" * r.randrange(4) + str(r.randrange(12))
    k = r.randint(1, n - 1)
    return ("-" * r.randrange(2) + "(" + expression(k)
            + " " * r.randrange(2) + r.choice("+-*/")
            + " " * r.randrange(2) + expression(n - k) + ")")

groups = [
    [" + ".join(str(i + j) for i in range(52)) for j in range(1400)],
    [str(i * 199937) for i in range(26000)],
    ["(1 / (4-4)) + " + expression(8) for _ in range(3200)],
    [expression(r.randint(1, 11)) for _ in range(5600)],
]
```
