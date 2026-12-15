# Keeping a character’s byte for membership tests

Phase 4, [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Base `5d029a9ed46df4b1584de5ef3eab750599e99d97`, code and tests
tree `15f902b99cfdcf589c1fccf7b0efd3202bb5d724` (before this
write-up). No changes to any official program, input, release flags
or language semantics.

## What changed

The compiler already makes the full character in a loop over a
string, even if it is about to ask whether the character occurs in
a small ASCII literal or a map with a one-byte lookup table. The
new code also keeps the leading byte that the loop just read. An
ASCII byte is the whole character. A multi-byte character starts
above 127 and cannot belong to an ASCII literal.

The [eligibility check](../../compiler/src/codegen/ascii_scan.rs)
requires at least one membership test of the unmodified loop variable
against a plain map or set variable. It excludes writes to that
binder, including in-out arguments, and nested `for` and `match`
bindings. The optimization uses the existing private-string gates
(no task, no-allocation, C library, breakpoint or RV64IM paths).
The generated loop still advances by its original UTF-8 width and
keeps the ordinary string value alive for other uses.

- A short nonempty ASCII literal can use the runtime’s existing
  two-word byte mask directly. It rejects high bytes.
- For a plain text-key map or set, use the byte only if it is
  below 128 **and the current map and its direct table exist**.
  A table slot holds entry index plus one; zero means absent.
  Otherwise use the ordinary character lookup, including its table
  warm-up. No pointer or lookup result is carried between uses.
  Writes can remove or rebuild the table. A checked read of a
  value by key is unchanged.

## Work and correctness

[Brackets](../../bench/tasks/08-brackets) reads 660,861 ASCII bytes
on the large input, with 20,000 LF-terminated lines. The programs
ignore unrelated characters. Thorn pushes openers and tests the
required opener at each closer; Rust pushes the corresponding
expected closer and tests that directly; C++ compares the last
opener before popping. Each can terminate the scan at the first
empty-stack close or wrong pair. These are equivalent verdicts,
not identical operations or data structures.

On separate instrumented copies of the old and new Thorn C, Rust,
C++ and an independent Python oracle, the trace of one LF at each
line start then every examined byte was identical: 545,423 bytes,
SHA-256 `24e9f5095d74f0531a204ed0bf20d1d34c81b3e558744c7eec36f5202fdc1b8a`.
The oracle examined 525,423 characters, pushed 150,827 times, saw
142,241 closers against a nonempty stack, 2,260 underflows and
4,041 mismatches, and counted 11,511 balanced lines. Maximum
depth was only eight. Timings used uninstrumented executables.

Twenty-one variants (the six stock/before/after builds below, both
Thorn dialects across the two C compilers, native builds and the
Rust controls) matched the oracle on the large input plus 147,272
extra lines and a completely empty input. These included all
137,257 strings of up to six characters over the six brackets and
`x`; mixed Unicode; embedded NUL and DEL; CRLF, blank lines and
no final LF; deep stacks to 131,072; and an early invalid closer
with a long ignored suffix. Another test compared 3,003 sequences
of map/set and literal membership against Python including removal,
replacement, non-ASCII insertion, aliases and source rebinding;
GCC and Clang agreed before and after in both dialects.

## Timings

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7,
rustc 1.92.0. Whole-process elapsed ms, including file input and
output, pinned to one CPU. Reported times are separate medians;
ratios are medians of paired rounds with 95% percentile intervals
from 4,000 paired resamples. Smaller is faster, and wins count
strictly lower elapsed time.

Before the change, two 108-round blocks put GCC Thorn at 6.000 and
5.962 ms vs repository Rust 5.812 and 5.781. The paired ratios were
1.0294 [1.0236, 1.0350] and 1.0324 [1.0271, 1.0365].
It was a small loss, with noise comparable to the difference in
shorter runs.

| 96 rounds each | Before | After | Stock Rust | After/before | After/Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|---:|
| CPU 8 GCC | 6.311 | 4.966 | 6.209 | .7805 [.7650, .7941] | .7981 [.7862, .8090] | 95 |
| CPU 8 Clang | 6.689 | 5.504 | 6.209 | .8244 [.8131, .8384] | .8914 [.8738, .9064] | 92 |
| CPU 7 GCC | 6.118 | 4.807 | 6.001 | .7866 [.7757, .7910] | .7943 [.7892, .8040] | 95 |
| CPU 7 Clang | 6.503 | 5.343 | 6.001 | .8271 [.8185, .8322] | .8929 [.8858, .9007] | 90 |

C++ took 6.889 and 6.746 ms in those blocks. Median peak RSS via
`wait4` stayed at 768 KiB for GCC and 896 for Clang, versus 1,676
Rust and 1,920 C++. Executable text shrank by 676 bytes under GCC
and 596 under Clang (`size`).

## Controls, not additional benchmark wins

On the official input (72 rounds), GCC Thorn took 4.830 ms vs
stock Rust 5.972. A Rust version which pushes openers like Thorn
took 5.950 using characters and 6.070 using bytes. Using bytes in
the stock version took 6.058. Keeping the same stack across lines
and clearing it each time gave 5.677 for characters and 5.888 for
bytes. GCC Thorn was ahead of all five variants in at least 66/72
rounds each.

**A hand-tuned Rust version still won**: 4.140 ms, with a paired
Thorn/Rust ratio of 1.1543 [1.1291, 1.1695]. It scans bytes,
reuses the opener stack and dispatches on a constant 256-byte
table: 0 for unrelated bytes, 1 for openers, required opener for
closers. These controls retain the same Rust input and output.

With CPU-native options on both sides (48 rounds), GCC Thorn went
from 6.092 to 4.783 ms vs Rust 5.934. Clang went from 7.921 to
6.442 ms, still behind native Rust. The default builds do not
use these flags.

| Other inputs, 24 rounds | GCC before | GCC after | Clang before | Clang after | Stock Rust |
|---|---:|---:|---:|---:|---:|
| Plain ASCII, no brackets | 3.943 | 2.453 | 4.036 | 2.756 | 2.016 |
| Mixed Unicode and brackets | 3.689 | 2.861 | 3.776 | 3.121 | 3.137 |
| Balanced, depth 3,072 | 4.509 | 3.134 | 4.575 | 3.824 | 2.003 |
| Invalid first byte | 1.230 | 1.181 | 1.284 | 1.332 | 1.709 |
| Repeated balanced lines | 4.398 | 3.308 | 4.739 | 3.924 | 2.820 |
| Random Unicode and brackets | 1.887 | 1.701 | 2.027 | 1.831 | 5.584 |

Stock Rust led GCC on three of these six inputs. Clang on invalid
first bytes showed a possible slowdown (1.0223 [0.9772, 1.0873]
paired). It did not recur in 80 Clang pairs on the same CPU
(1.484 → 1.437 ms; 0.9637 [0.9443, 0.9879]) or in an independent
120-round repeat on CPU 6 (1.152 → 1.127 ms).

## Builds and unchanged programs

In 40 pairs with a primed runtime and no executable cache hits,
GCC builds took 173.959 → 170.122 ms (paired ratio 0.9847
[0.9584, 0.9961]); Clang took 217.894 → 211.265 (0.9683
[0.9331, 0.9880]). In 16 GCC pairs with empty caches, 1,043.997 →
1,033.533 ms, the paired ratio was 1.0029 [0.9589, 1.0169].
No clear cold-build advantage.

The GCC 38-program screen used baseline, duplicate baseline, candidate
and stock Rust. Each Thorn arm had six primed builds. All 2,280
output checks passed (two small inputs, one large warm-up and twelve
timed large runs per arm), plus 228 separate Clang checks. **Only
Brackets changed** in either dialect’s generated C and the default
dialect’s GCC and Clang loaded images (compared with
`objcopy -R .note.gnu.build-id -O binary`). Over the other 37 programs,
geometric means of after/before separate medians were 0.999896 for
runtime, 0.999975 for RSS and 0.99691 for primed builds.

- Brackets moved from 5.969 to 4.664 ms vs Rust 5.864. The number
  ahead by **paired median** rose from 33 to 34 of 38. The count
  by separate medians stayed at 34: unchanged Orders moved the
  other way.
- The count with paired upper bound below 1 went from 29 to 31;
  unchanged Primality also crossed that line. Anagrams, Roman,
  Orders and Matmul overlapped parity. Expression trees, Shortest
  paths and JSON remained slower. The reference programs are not
  all doing equivalent work, especially on those last three.
- Whole-suite elapsed geometric mean vs Rust was 0.76065 before,
  0.75844 for a duplicate baseline, 0.75565 after. This is evidence
  for one specific improvement, not a general speed claim.

We retested other tasks if the paired ratio or ratio of medians
exceeded 1.03 for runtime, RSS or primed builds. Three runtime results (Spiral,
Grades, Orders) and eight build results (Primes, Bank, Text wrap,
Orders, Maze, Bigint, LRU and Trie) triggered that screen. With
32 additional runtime pairs and 14 build pairs per flagged task,
none of the 11 flags repeated above 1.03 by either method. Intervals still allow small effects.

## Verification

Formatting, strict all-target Clippy, and 225 workspace tests passed
including the debug allocator and new run, panic and compiler-selection
fixtures. Both GCC sanitizer golden suites passed (ASan + UBSan,
then UBSan; both with
float-cast-overflow, no recovery, non-PIE, leak detection off for
ASan). The unmodified pinned-seed bootstrap `--verify` passed,
including identical stage 1–3 C and CLI hashes, 1,342 sources,
645 exact structured diagnostics and standalone golden checks.
This does not add the optimization to the separate self-hosted
compiler. The optional browser test was not run locally. No Windows
or macOS timing claims.

A separate review of the code and fixtures verified 234 output
comparisons, 212 paired guard and language cases, 112 oracle runs
including all valid Unicode scalar values, five malformed-input
checks and 16 diagnostic comparisons. On CPU 6 the reviewer also
rebuilt the compilers and checked the official input in 48 rounds:
GCC 6.071 → 4.697 ms vs Rust 5.981 and opener-stack Rust 5.958;
Clang 6.424 → 5.315. In a second 40-round comparison GCC took
4.732 vs stock Rust 5.951, reusable byte-stack Rust 5.774 and
table Rust 4.123. Those independent timings used Python elapsed
time around the child process with files open, not the runner
used for the main timings.

## Reproduce

Start with the [two clean checkouts and scorecard function](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
using the base above. SHA-256 of `bench/tasks/08-brackets/tests/3.in`:
`a7c4b5e5b4bfea2028d0404f6a89f34b98cb6fe7d2ce3b7e6a6c99cfaa404ad0`.

```sh
compare -t 08 --rounds 96 --build-rounds 40 --seed 8031 --json brackets.json
THORN_CC=clang compare -t 08 --rounds 96 --build-rounds 40 --seed 8032 --json clang.json
compare --rounds 12 --build-rounds 6 --seed 8080 --json suite.json
```

The scorecard uses its own shuffle and includes C++. For these
measurements, use `thorn build`, `rustc --edition 2021 -C opt-level=3`
and `g++ -O2 -std=c++17`. Time only the child from before spawn to
`wait4`, using the scorecard's child runner with file-backed standard
streams. Check output after each run. For each group use Python
`random.Random(seed)`: shuffle once for a warm-up, then repeatedly
shuffle that list and shuffle the list of its cyclic rotations.
Bootstrap with fresh seed 8028 per comparison. CPU 8 unless noted.

- Baselines: seeds 8001 and 8002 (CPU 7); GCC before, Rust, C++.
  Focus: 8031 and 8032 (CPU 7); GCC before/after, Clang before/after,
  Rust, C++.
- Rust variants (8033): GCC before/after, Rust stock, opener
  characters, opener bytes, stock bytes, reused characters,
  reused bytes, then table. Native (8034): GCC before/after and
  Clang before/after with `-march=native`, then Rust with
  `-C target-cpu=native` and stock Rust.
- Alternate inputs in table order (8035–8040): the six focus
  builds plus reused bytes and table Rust. Clang early-failure
  retest (8041): before/after. Use 18,000 copies of a closing
  parenthesis followed by six copies of `[()()]` and CRLF.
- Builds on CPUs 5–8: #08 seed 8066, GCC before/after then Clang
  before/after; cold pairs seed 8056. Remove only the executable
  cache between primed builds. Suite: 8080 plus task number, stock,
  stock again, candidate, then add Rust for timing and continue
  with the same random generator. Retests: 8178 plus task number
  for the two Thorn builds.

Python generators for the six timing controls (encode as UTF-8):

```python
import random
r = random.Random(800932)
inputs = [
    "lorem ipsum sit amet dolor | x01234567890\n" * 16000,
    "雪a(b)c😀é[漢字]🤔{é}\t\né)🦉☃\n" * 16000,
    ("([{ " * 1024 + "}])" * 1024 + "\n") * 96,
    (")" + "[()()]" * 6 + "\r\n") * 18000,
    ("()[{}]a(([]){})xyz" * 2 + "\n") * 18000,
    "\r\n".join("".join(r.choices("éЮह佳🚗\r\0\x7f(){}[]a☃?\\|ç²",
                                   k=r.randint(0, 200)))
                for _ in range(6400)),
]
```
