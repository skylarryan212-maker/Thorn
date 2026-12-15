# LRU: borrowed input rows and private integer-map deletion

The unchanged [LRU cache](../../bench/tasks-phase4/32-lru) took **64.359 ms
instead of 94.131 ms** on Linux/GCC. Repository Rust took **80.840 ms**
and C++ **85.267 ms**. Peak memory fell from **19,144 to 16,896 KiB**.
This is a compiler change, not a new cache policy or an updated solution.
It is not a lead over a hand-tuned Rust byte scanner (42.814 ms in a
separate comparison).

## Work checked

All three programs read 1,000,000 events, keep a capacity of 40,000
and store keys, values and two links in four arrays indexed from 1.
Slot 0 is the sentinel. A hit or overwrite promotes a node to the front;
a new insertion into a full cache replaces the least recently **used**
node, not the earliest inserted. All print hits, misses, sum, evictions
and the ten most recent keys.

A separate Python ordered-dictionary replay and instrumented Rust and
Thorn builds agreed on the event counts: 290,640 hits, 358,535 misses, 157,251 overwrites,
193,574 inserts, 153,574 evictions, 601,465 unlinks, 641,465 moves to
the front. The sum was 145,713,050,247,037. Timing excludes instrumentation.

The algorithm is shared, not the implementation. All read the whole input.
Rust iterates lines and ASCII whitespace fields lazily. C++ scans bytes. Both reserve the map
and use machine-word links. Thorn already held the input, iterated line
windows and read only needed split fields. Its checked integer arrays use
32-bit storage for these values and can widen. Thorn still tests membership
then performs a second lookup on every hit or overwrite (447,891 second lookups);
Rust and C++ reuse the first result.

## What changed

- [Line windows](../../compiler/src/codegen/line_window.rs): a loop
  variable read only by an eligible initial whitespace split need not be
  copied. Keep the source alive, use the existing bounded scan for the
  row end, strip a terminal CR and pass the byte interval to the existing
  [field reader](../../compiler/runtime/thorn_rt.h). Only literal indices
  0–3, used for integer conversion or comparison with string literals,
  qualify. Missing fields and conversion errors still occur when accessed.
  A row used elsewhere or a split that escapes keeps the old path.
- [Private maps](../../compiler/src/codegen/int_index.rs): an initially
  empty integer-to-integer map used for membership, lookups and plain
  assignments can now use the existing point table with a standalone
  discarded pop. No iteration, exposed order, captured map, alias, inout
  access, recovery, compound update or consumed pop is admitted here.
  Existing accumulators still exclude deletion. The old representation
  tracked insertion order in a separate array, marked dead slots and
  periodically compacted it.
- [Deletion](../../compiler/src/codegen/int_index.c) closes the hole
  by moving a following cell only if its probe path crosses that hole.
  Masked distances handle wraparound. Zero remains a separate key.
  Missing keys still panic. Once a deletion succeeds, a new nonzero
  insertion grows the table at half occupancy rather than 13/16, to
  leave room between clusters. The erase itself never grows the table.
  This trades potential extra space for shorter searches. Neither new
  path is selected for C libraries, no-allocation builds, breakpoints
  or non-hosted code.

The two paths are independent. In 25 balanced rounds, suppressing each
proof in a **private diagnostic copy** by adding a row or map observation
guarded by the impossible event count below zero gave these GCC medians:

| Stock | Neither | Borrowed rows only | Point table only | Both |
|---:|---:|---:|---:|---:|
| 94.013 ms | 93.457 ms | 80.117 ms | 76.304 ms | 63.527 ms |

Thorn converted 1,350,825 integers in the event loop, compared 1,000,000
operation names and identified 2,350,825 field spans in both builds.
Both made 3,979,451 checked array reads and 4,313,189 checked writes.
The change removed 1,000,000 copies (12,893,391 row bytes, **not** a
million allocations). Counted runtime allocator calls fell from 367 to
322. The old table rebuilt 27 times; the new one grew 15 times.
Instrumented lookup loops inspected 2,646,818 vs 2,306,412 slots.
These exclude separate placement/deletion scans. Hash evaluations,
including those during relocation, went **up** from 1,795,039 to 1,946,426.

## Measurements

Base `403a56480a154328802b849ffc209f5c0ece0809`; implementation/test tree
`4d54970370c6cee88d12532d373bdbf46252467c` before the fixture-header alignment
and this report. Linux x86-64
AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc 1.92.0.
Release `thorn build`, Rust edition 2021 `-C opt-level=3`, G++ `-O2 -std=c++17`.
Single pinned CPU, fresh processes including startup, parsing and output;
one warm-up per arm, randomized balanced rotations. Peak RSS via `wait4`.
Medians and within-round ratios (95% percentile bootstrap with 3,000
resamples in the main block). The 414 outputs in this block matched exactly.

| 45 rounds | Stock ms | After ms | After / stock | After / Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|
| GCC | 94.131 | 64.359 | 0.684 [0.677, 0.690] | 0.804 [0.793, 0.817] | 43/45 |
| Clang | 92.482 | 61.520 | 0.670 [0.664, 0.681] | 0.769 [0.760, 0.780] | 44/45 |

Peak RSS with Clang fell from 19,284 to 17,024 KiB. Rust used 17,044 KiB
and C++ 18,028 KiB. In a separate 20-round pilot the GCC medians were
94.195 → 64.035 ms vs Rust 78.742 ms (20/20 wins).

### Rust controls

Additional private Rust versions kept the event order, promotions,
evictions and all five output lines. Signed keys, values and totals with
overflow checks, no index reservation, and membership before a separate
lookup took **81.032 ms**. Changing only the stock integer hasher to a
deterministic wrapped multiplication (not an equivalent randomized hash)
took **65.771 ms**. Also narrowing keys and values to u32 as allowed by
the task took **66.559 ms**. The gap to these versions is much smaller.

In a fresh 30-round block a stronger **Rust** control also replaced
line splitting and standard parsing with a safe byte cursor over the
same valid ASCII operations and bounded numbers. It won **30/30** vs GCC:
**42.814 ms**, versus 69.906 ms for compact/hash Rust with the ordinary
parser, 81.386 ms for stock Rust, 68.178 ms for Thorn/GCC and 62.833 ms
for Thorn/Clang. The scanner checks neither malformed operations nor
numeric overflow like a general parser. It matched all three official
and eight alternate outputs. This suggests parsing is worth investigating;
it does not change the official comparison.

### Alternate inputs

All rows below used 180,000 events, the Python oracle, and 18 balanced
rounds with both C compilers, stock Rust and compact multiplicative-hash
Rust. The table shows medians in ms. Both Thorn backends improved on
their own prior medians in all eight. On sparse random keys the GCC/Rust
ratio was **1.014 [0.948, 1.042]**, inconclusive. Peak GCC RSS on skewed
keys rose **2,816 → 2,944 KiB**; the remaining seven were flat or lower.

| Distribution | Capacity | GCC before | GCC after | Rust | Compact/hash Rust | Clang after |
|---|---:|---:|---:|---:|---:|---:|
| Three keys | 1 | 10.882 | 8.558 | 9.904 | 8.504 | 7.308 |
| Sparse | 40,000 | 18.178 | 16.023 | 15.502 | 14.545 | 14.950 |
| Frequent updates | 2,000 | 10.142 | 8.514 | 10.016 | 9.771 | 7.569 |
| Sliding | 32,768 | 11.580 | 7.634 | 9.146 | 7.891 | 7.028 |
| Skewed | 8,000 | 9.545 | 8.193 | 8.623 | 8.056 | 7.358 |
| Large fill | 100,000 | 19.122 | 12.157 | 14.518 | 12.408 | 11.621 |
| Growth boundary | 53,248 | 18.181 | 11.063 | 15.889 | 12.024 | 10.834 |
| Read-heavy | 4,096 | 10.472 | 7.608 | 8.407 | 6.943 | 7.234 |

## Build cost and regression checks

Primed builds (cached runtime, executable cache empty) were noisy.
The first GCC block took 370.70 → 377.98 ms (18 pairs, median paired
delta +14.76 ms, 95% interval −26.01 to +35.30 ms). A second stock
arm was itself 8.7% below the first by paired ratio. Clang took
374.07 → 365.54 ms (15 pairs, −12.09 ms [−103.79, +23.41]).
A CPU-8-only repeat kept all builds on the same CPU instead of CPUs
5–8. GCC took 396.51 → 336.08 ms (24 pairs, −59.46 ms [−65.54,
−49.55], second stock arm 395.02 ms). Eight completely cold GCC build
pairs took 1,158.35 → 1,293.09 ms (paired ratio 1.130 [0.987, 1.158]).
The single-core cold repeat (eight additional pairs) took
1,289.26 → 1,249.48 ms (paired ratio 0.990 [0.905, 1.066]).
Build intervals use 5,000 resamples. Do not generalize the pinned
build result to other environments.

An updated runtime header invalidates the old cache. The complete
emitted C text changes with the header, but after removing each build's
exact runtime header, the other **37/37** program bodies matched byte for
byte in both language modes. GCC loaded images (flat binary excluding the
build-ID note) matched for those same 37, including the previous ten
targets. Clang likewise matched on 37/38 loaded images
and all 228 output checks passed. The full binary hashes, which can
include build IDs, are **not** the image comparison.

The 38-program GCC block used before, the same executable as a noise
control, after, and Rust; two small fixtures and one warm-up plus 12
timed runs on each large fixture. All **2,280** output checks passed.
Other-37 geometric means after/before were **0.9998× runtime, 1.0000×
RSS and 1.0081× primed build time**. For the whole suite Thorn's
separate runtime median beat Rust on 31 → 32 programs; paired median
ratios below 1 counted 30 → 31. Near ties can change these counts;
only LRU changed code. This is a repository comparison, not proof of
equivalent internal work in every other task.

One runtime (05) and six build ratios (08, 09, 26, 27, 29, 36) were
more than 3% slower by paired median; initial build intervals for 27 and
36 also cleared that threshold. Repeating all seven with 36 runtime and
12 build rounds gave worst median changes of +0.47% runtime, flat RSS
and +2.42% builds. No >3% slowdown repeated. Build intervals still
allow noise above 3%; this does not prove zero cost.

A separate signed-key replay used 578,976 operations and 225,653 expected
outputs, including growth, repeated deletes and refills, wide keys,
zero, resets and both signed extremes. It passed in both language modes
on stock and candidate, with the candidate also run under GCC address,
undefined-behavior and float-cast-overflow sanitizers with and without
the debug allocator. Another 27 inputs compared missing keys, conversion
errors, malformed or missing fields, CRLF, tabs and final lines without
newlines. Stock and candidate exit status, stdout and stderr matched.
In both modes the hosted compilers before and after reported the exact
missing key (`key not found: -17`), while both standalone compilers
reported `key not found`. The new fixture checks their common substring.

Formatting, strict Clippy, 220 workspace tests, two release golden
passes (ASan+UBSan, UBSan; both with float-cast-overflow), and the
pinned three-stage bootstrap passed. The stage-2 compiler ran the
new fixtures and all three LRU inputs in both modes. These are
Linux results, not Windows or macOS performance measurements.

The initial CI failure was in the **standalone test size**, not a
mismatched result. Its ordinary corpus compiles at `-O0` with the debug
allocator and kills each process after five CPU seconds. The standalone
compiler still uses an ordered map: each deletion updates the surviving
slot positions. Both pre-change and candidate stage-2 compilers emitted
identical C for the 40,001-key test. It was killed under that CPU bound
in both modes; under the same 640 MiB address limit but a longer
diagnostic-only CPU allowance it passed in 7.13–7.23 CPU seconds,
peaking at 11,392 KiB. The ordinary fixture now uses 1,537 keys and
769 deletions, still covering wraparound, post-deletion growth, reset,
zero, and signed extremes. It passed on both stage-2 compilers in both
modes below 0.02 CPU seconds on this host. The hosted test separately
runs the same source with all 40,001 keys in both modes, also under the
debug allocator. No corpus limits, compiler settings or performance
workloads were changed.

## Reproduce

Use the [two-checkout instructions](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the base above. Large input SHA-256:
`b9a2242a787de7c40a2f89bae7cb2ebb6075b61ca92245051c34ece521f6fe49`.

```sh
compare -t 32 --rounds 45 --build-rounds 18 --seed 32900 --json lru.json
THORN_CC=clang compare -t 32 --rounds 45 --build-rounds 15 --seed 320044 --json clang.json
compare --rounds 12 --build-rounds 3 --seed 320041 --json suite.json
```

These reproduce the comparison, not the exact schedule or private controls.
For the main block shuffle GCC after, GCC before, Rust, Clang after,
Clang before, C++, signed-checked Rust, compact/hash Rust, hash Rust
with Python `random.Random(32900)` for warm-up, then shuffle this order
and its nine cyclic rotations each block. Use seed 32901 for the two
independent proof controls, and 320041 + task number for suite timing.

For alternate row i (zero-based), seed Python `random.Random(32800+i)`.
For each zero-based event j draw u with `random()`, then use
`randrange(N)` for keys and `randrange(1000000001)` for put values.
Use (N, put probability) = (3, .55), (1000000001, .65), (128, .90),
(sliding, below), (160 except 64000 every seventh j including zero, .30),
(140000, .50), (70000, .50), (10000, .04). Sliding inserts j//3 then
reads the preceding two keys modulo 1000000001, with no key draw.
Large fill and growth boundary begin with sequential puts through
capacity, no key draw; read-heavy forces puts for the first 6000 events.
Use seed 32910+i for the rotations.
