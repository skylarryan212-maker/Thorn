# Checked text runs in delimiter scans

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Base `6c5df3368c311a7311bcab756dbe6df3c7548cc9`. Code and fixtures
tree `c02171c077450da83c64c56249bbb8e3f1d1e983` before this report.
Same benchmark programs, inputs, compiler flags, expected outputs and
language rules. Neither a JSON library nor a new language feature.

## What changed

The [scanner proof](../../compiler/src/codegen/text_run.rs) looks for a
loop over a string. Its **first** statement must test a local Boolean, an
integer used as a condition or an integer's equality/inequality with a
literal. When true:

- One or two tests compare the current character to single-byte ASCII
  delimiters. Only the ordinary, non-delimiter branch has a required
  body: append that character to a local string, optionally increment a
  separate `int` by one. The counter cannot be the guard variable.
- The path ends with an unconditional `continue`. Nothing else can observe
  each ordinary append. The original body processes every delimiter and
  the last character if no delimiter remains, so the loop binding after
  the loop, empty inputs, breaks and returns keep their original meaning.
- The [run helper](../../compiler/src/codegen/text_run.h) copies a span
  from the held input snapshot after the usual checked, copy-on-write
  reserve. It counts characters, not bytes. On GCC/Clang with SSE2, a
  16-byte load entirely inside the string stops before either delimiter
  or the first high bit. From there, or without SSE2, scalar code uses
  the original bounded UTF-8 widths. This does not assume valid UTF-8.
  If even the remaining **byte** count could overflow the counter,
  use the original checked increment and error location instead.

A second path batches a run of ASCII digits in the same loop. It requires
a nonempty local string, an immediate `if ch.isdigit` and exactly
`text+=ch;continue` on that same string. Earlier branches must have
side-effect-free scalar guards and end in `continue`: reaching this path
means they were false, and appending a digit cannot change them. Keep the
last digit as the binding even at end of input. Numeric conversion and
error handling remain in the program.

The character is still a real string. Its known first byte can answer
one-byte literal and digit tests, or the existing ASCII membership test.
One-byte characters are immortal. A cleared append buffer can hold a new
ASCII character in place only when uniquely owned with space. Other
assignments keep normal ownership. The proof rejects changes to the
binding (including `&` arguments), nested `for` and `match`, and functions
with inout parameters. Existing private-string exclusions apply, including
task workers, C exports, no-allocation functions, debugger breakpoints and
RV64IM.

## Are the programs doing the same work?

[JSON statistics](../../bench/tasks-phase4/24-json) specifies one valid
document, integer numbers and no surrogate escapes. This measures those
programs, **not** general JSON validation. Thorn reads a flat character
stream and decides if a string is a key *after* decoding it. Rust and C++
use recursive byte parsers, keep decoded keys and count non-key lengths.
Rust parses integers from input spans; Thorn builds integer strings first.

Private controls on the same document (30 rounds, median ms; all 30
small, medium and large output checks across ten builds passed):

| Change from stock | GCC Thorn before | Rust |
|---|---:|---:|
| None | 71.247 | 39.891 |
| Change value-string work only | 61.429 | 48.962 |
| Change number-string work only | 68.095 | 40.971 |
| Both changes | 55.889 | 50.286 |

Thorn adds a container-state stack to skip keeping non-key values, and/or
accumulates signed integers with checked arithmetic. In the other
direction Rust decodes non-key values and/or owns the number strings,
passing those strings through `black_box`. These controls don't make the
parsers identical. The extra work matters but removing both costs from
old Thorn was not enough to match stock Rust. Don't add the differences.

The unchanged Thorn program still materializes the same data. In
separate untimed builds with both C compilers, the complete transcript
of 331,171 key occurrences, 122,058 non-key strings and 113,457 number
strings matched Python before and after. To reproduce, record a string
at its closing quote, or a number immediately before conversion: two
little-endian signed 64-bit fields (decoded scalar count or −1 for a
number, byte count), then its exact bytes. In lexical order, decode
each string token with Python `json.loads` and leave number tokens as
written. The 13,966,066 bytes have SHA-256
`9446b06d0d615c53aab1819764ab66fabfd31633ec6e3c0941b8471c83f4360e`.
The ordinary loop bound a character 8,328,577 times before and 3,949,545
after. The helper copied 4,098,084 bytes in 541,044 ordinary runs;
113,446 digit runs copied 458,614 bytes. These are software counters,
not a claim about physical memory traffic.

## Unchanged official workload

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc
1.92.0. Whole-process median wall times in ms including input and output.
Ratios are medians of within-round ratios, with descriptive 95% percentile
intervals from 4,000 paired resamples. These are not adjusted for selecting
a workload or for multiple comparisons.

| CPU / rounds | Compiler | Before | After | Rust | After/before | After/Rust | Wins vs Rust |
|---|---|---:|---:|---:|---:|---:|---:|
| 8 / 72 | GCC | 70.899 | 35.412 | 39.105 | 0.4990 [0.4942, 0.5026] | 0.9069 [0.8979, 0.9128] | 67 |
| 8 / 72 | Clang | 68.566 | 37.781 | 39.105 | 0.5482 [0.5450, 0.5524] | 0.9652 [0.9594, 0.9734] | 61 |
| 7 / 60 | GCC | 70.998 | 35.417 | 39.197 | 0.4979 [0.4911, 0.5014] | 0.8996 [0.8924, 0.9087] | 58 |
| 7 / 60 | Clang | 68.945 | 37.815 | 39.197 | 0.5489 [0.5460, 0.5532] | 0.9598 [0.9544, 0.9648] | 53 |

On CPU 8 C++ took 41.505 ms. Median peak RSS (`wait4`) was unchanged at
8,960 KiB for GCC and 9,088 for Clang, versus 9,248 for Rust and 17,136
for C++. Executable text (`size`) shrank by 293 bytes on GCC and 5 on Clang.

**Tuned Rust still wins.** In a separate 36-round comparison, borrowing
unescaped keys from the input with `Cow` and using the original decoder
for escaped keys took **33.439 ms**, versus stock Rust 39.137, CPU-native
Rust 39.468, GCC Thorn 35.232 and Clang Thorn 37.621. The GCC/Rust tuned
paired ratio was 1.0464 [1.0413, 1.0745]. Turning off the SSE2 run helper
with `-U__SSE2__` gave 38.988 ms on GCC (roughly tied with stock Rust) and
41.288 ms on Clang (slower). These controls did not change official builds.

A closer Rust control uses the same flat state machine, delayed key
decision, `chars()` iteration, a map for simple escapes, reusable
strings for every key, value and integer, and a frequency map that
clones each key on first insertion only. The order and values match;
library routines, data layout and memory management still differ. With
36 rounds (seed 2465), GCC Thorn took 70.702 ms before and 35.165 after,
Clang Thorn 37.597 after, repository Rust 39.503, and the flat
Rust scanner 40.796 with `-C overflow-checks=on` and 38.205
without it, in that initial timing order. All passed the three fixtures.

| Other valid documents, 18 rounds | GCC before | GCC after | Clang before | Clang after | Rust | C++ |
|---|---:|---:|---:|---:|---:|---:|
| Long ASCII values | 23.262 | 2.339 | 20.906 | 2.302 | 4.738 | 8.540 |
| Signed integers | 21.209 | 6.870 | 18.809 | 7.213 | 5.990 | 9.356 |
| Tiny values | 6.804 | 5.739 | 6.986 | 6.568 | 3.627 | 5.355 |
| Escapes | 13.711 | 12.342 | 13.790 | 11.996 | 7.681 | 8.911 |
| Raw Unicode | 21.900 | 6.700 | 18.821 | 6.481 | 9.957 | 12.953 |
| Many distinct keys | 20.683 | 13.307 | 20.302 | 13.910 | 21.951 | 25.677 |
| Pretty printed | 7.158 | 6.296 | 8.726 | 7.805 | 5.981 | 6.116 |

Both Thorn builds improved on all seven additional documents; stock
Rust nevertheless led GCC on four. The many-key case traded speed
against memory relative to Rust (9,780 vs 7,500 KiB). All outputs also
matched the repository Python implementation, including the scalar
and `-funsigned-char` builds. This win depends on input mix.

## Builds and regression screen

Primed builds keep the compiled runtime but not an executable cache hit.
Cold builds start with an empty Thorn cache. First build excluded per group.
These are unpinned wall times in ms.

| Build / pairs | Compiler | Before | After | After/before |
|---|---|---:|---:|---:|
| primed / 24 | GCC | 326.032 | 348.858 | 1.0730 [1.0503, 1.1011] |
| primed / 24 | Clang | 406.211 | 425.004 | 1.0354 [1.0169, 1.0708] |
| cold / 6 | GCC | 1174.939 | 1179.172 | 1.0253 [0.9852, 1.0609] |
| cold / 6 | Clang | 1069.201 | 1088.322 | 1.0155 [0.9915, 1.0731] |

All 38 programs: GCC baseline, a duplicate baseline, candidate and
stock Rust. Two smaller cases, one large warm-up and 12 timed large
runs each (2,280 outputs), plus Clang before/after on all three inputs
(228 outputs). Output comparisons used scorecard whitespace rules. The
other 37 emitted C files in v0 and v1 and their GCC and Clang loaded
images matched the originals byte for byte after excluding build IDs.

| GCC vs stock Rust | Lower separate median | Lower paired median | Paired interval below 1 | Geometric mean runtime ratio |
|---|---:|---:|---:|---:|
| Before | 35/38 | 35/38 | 33/38 | 0.7552 |
| Duplicate before | 35/38 | 35/38 | 34/38 | 0.7538 |
| After | 36/38 | 36/38 | 34/38 | 0.7409 |

Only JSON changed code. Shortest path (2.0878 [1.9857, 2.1207]) and
matrix multiplication (1.0750 [1.0484, 1.1271]) still trail Rust, as
on both baselines. Orders (0.9861 [0.9708, 1.0279]) and JSON (0.9011
[0.8834, 1.0029]) straddle parity in the short run. The longer JSON
measurements above are separate, not a replacement in the table.
All 15 previous optimization targets still had lower paired median
times than repository Rust.

For the other 37 programs the geometric means of after/before ratios
of medians were 0.9990 for runtime, 1.0000 for peak RSS and 0.9975 for
primed builds. Retest any non-target above 1.03 in either the ratio
of medians or median paired ratio versus the first baseline. This
flagged FizzBuzz runtime (1.0407 paired), and primed builds of
Palindromes, RLE, Caesar, Roman numerals, N-body, Maze and Trie.
Repeating those eight tasks with 36 timed runs and 12 builds per
variant gave FizzBuzz 0.9869 [0.9686, 1.0179] and paired build ratios
0.9878–1.0252. No repeated point estimate for those flags exceeded
1.03. This does not rule out every regression: RLE's build interval
still reached 1.1363.

## Verification

[Proof tests](../../compiler/tests/text_run.rs) check both dialects
and reject changed counters, side effects, mutable binders, non-ASCII
delimiters and invalid digit shortcuts. The [run fixture](../../tests/run/text_run.th)
exercises aliases, empty input, final digits, multibyte text, embedded
NUL and observable last bindings. The [overflow fixture](../../tests/panic/text_run_overflow.th)
still exits 101 at the original increment on line 6 in both dialects
and with both compilers.

A separate scanner with a NUL delimiter and a loop appending to its
own input matched Python on 1,513 rows (182,985 output bytes). Both
dialects, before and after: GCC, Clang, GCC with scalar helper and GCC
ASan/UBSan plus the debug allocator. Eight additional irregular byte
sequence cases matched the baseline in output, status and diagnostics.
LeakSanitizer was disabled; runtime debug allocation checks remained
enabled. The PR records the full workspace, sanitizer and bootstrap
results. All timings here are Linux x86-64, not Windows or macOS.

## Reproduce

See [scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard).
Large input SHA-256
`b3aa4c92a1487c43740ad028cc327ebc969cb38487b3cd1dc628ec1c94744a07`.

```sh
compare -t 24 --rounds 72 --build-rounds 24 --seed 2451 --json json-gcc.json
THORN_CC=clang compare -t 24 --rounds 72 --build-rounds 24 --seed 2451 --json json-clang.json
compare --rounds 12 --build-rounds 6 --seed 24080 --json suite.json
```

The scorecard has its own ordering. Here, build the two Thorn compilers
in release mode. Use `thorn build` with GCC or Clang, `rustc --edition
2021 -C opt-level=3` and `g++ -O2 -std=c++17`. Run the scorecard child
timer, spawn through `wait4`, with regular files. Compare results outside
the timer. Shuffle each group with Python `random.Random(seed)` once for
a warm-up, then repeatedly shuffle that order and shuffle its cyclic
rotations, truncating the final group. Use fresh seed 8028 per interval.
Runtime on CPU 8 unless stated.

- Focus: seeds 2451 and 2461 (CPU 7); GCC before/after, Clang
  before/after, Rust and C++ in that initial order. Build-only groups
  24224 primed and 24324 cold use the first four.
- Work controls 24150: Rust, C++, Rust decoding values, Rust owning
  numbers, Rust doing both, before GCC and Clang, then before GCC
  skipping non-key materialization, using signed accumulation, and both.
  Rust controls in 2453: after GCC, after Clang, stock Rust, Rust with
  `-C target-cpu=native`, borrowing Rust, then after GCC and Clang with
  `-U__SSE2__`. For the borrowed version, scan from one byte after the
  opening key quote to a quote or backslash. Borrow a checked `&str`
  directly for the former; otherwise use the original full key decoder.
  Keep `HashMap<Cow<str>, u64>` and sort as before.
- Suite: 24080 plus task number; GCC baseline, duplicate baseline,
  candidate. After the builds add Rust to the same random generator
  for timing. Clang checks use 24180 plus task number. Retests use 24400
  plus task number without Rust.
- Additional inputs: same order as focus, seed 24588 plus UTF-8 byte
  length. Generate with Python `json.dumps(doc, ensure_ascii=esc,
  indent=level, separators=(',', ':'))`, no trailing LF.

```python
# doc, esc, level
cases = [
    (['abcdefghijklmnop'*32]*6000, False, None),
    ([0,-9,13,-10**15,10**15,33101]*42000, False, None),
    (['','x','0','yz',None,True,False]*40000, False, None),
    ([{'é\\q':'\b\f\r\t"é\\','漢字':'\u0000\u200d\n','x':-17}]*23340, True, None),
    ([{'k🕐':'🚌🌲aλβü漢字ἐ'*12,'meta-α':'é'*34,'st':101}]*10720, False, None),
    ([{'record'+str(i):i,'v':i%2==0,'s':['x','y']} for i in range(48500)], False, None),
    ([{'a':[],'b':False,'c':None,'d':{},'e':[4,18,-1]}]*12300, False, 3),
]
```
