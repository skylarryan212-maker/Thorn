# Adaptive storage for private integer-pair heaps

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
Base `c3328433261d7fe96bbf9e1da2bdc8f76c485ffe`. Compiler and tests tree
`e0801d3dfaa4f263a1c9de3958ebd90f67ea3513`, before this note and
the handoff update. No benchmark, input, flag, expected output or
language rule changed.

## What sped up?

[Shortest paths](../../bench/tasks/20-shortest-path) spends most of its
time ordering pairs. The compiler already knows when a local queue can
use a [private representation](../../compiler/src/codegen/packed_heap.rs).
It stores two signed 32-bit fields as a single word in lexicographic
order and widens for larger fields. This change keeps that proof and
adds an [adaptive representation](../../compiler/src/codegen/pair_bins.c)
for busy queues whose live values are clustered.

- Count pops with at least 16,384 live entries. On the 512th, check that
  all packed pairs share the same upper bits in **each** field. This is
  a single attempt per initialization, not an assumption about new keys.
- Varying low 12 bits of the first field select 4,096 buckets. Two levels
  of masks locate the first occupied one. Order only its ties: low 16
  bits of the second field select a multiplicity and three levels of
  masks. Summary bits name nonempty children, so trailing-zero operations
  never see a zero mask. Popping one copy never drops other copies.
- A new tie enters the active group, even when its second field sorts
  earlier. Without active ties all priorities compete again. An earlier
  first field during active ties, either prefix changing, a wide pair,
  reaching the signed 32-bit count limit, or a push with fewer than 128
  live entries restores the packed heap **before** the push. Pop into a
  sorted array, already a valid binary heap, then use the original path.
- Allocation sizes stay checked. The live count bounds every 32-bit
  multiplicity and bucket length, including during migration. The old
  wide-pair and empty-pop behavior remains. Ordinary lists and aliased
  heaps cannot opt in. There is no graph recognition or pruning.
  This keeps the binary fallback, not the separate four-way design in
  [PR 50](https://github.com/skylarryan212-maker/Thorn/pull/50).

The choice trades latency on a migration, first use of a large tie group
or restoration for cheaper subsequent operations. A migration or restore
can be linear; it is not a worst-case latency optimization. The table
takes about 329 KiB on this host, plus the dynamic bucket arrays, and
part of the old and new storage can coexist. Unusual distributions or
discarding the queue just after conversion can lose.

## How much work do these programs do?

On the large fixture: 20,000 vertices, 100,000 undirected edges (eight
self-loops, 22 repeated endpoint pairs beyond their first occurrence),
weights 0–1,000 including 100 zeros. All 20 sources differ. Thorn caches
each source's result but gets no hits here. The two smaller fixtures do
repeat sources. Stock Thorn queues **every** path to an unsettled
neighbor. Stock Rust and C++ queue **only strict improvements** and
recompute for each query. Neither policy stops at the destination.

Counting pushes including the initial entry, and adjacent equal pops
within a search, gives:

| Policy | Pushes = pops | Equal first fields | Exactly equal pairs | Peak entries | Max queued distance |
|---|---:|---:|---:|---:|---:|
| All unsettled | 1,999,860 | 1,963,177 | 5,685 | 72,711 | 2,693 |
| Strict improvements | 797,838 | 767,336 | 0 | 25,511 | 2,403 |

Both settle 400,000 vertices and scan 4,000,000 adjacency entries.
A simple path plus one edge costs at most 20,000,000 on this fixture.
This is not a claim of identical signed/unsigned overflow semantics on
arbitrary input. The candidate performed **the original Thorn work**.
It switched once per search with 19,984–20,419 entries and never restored
on the large fixture. Neither smaller one switched.

Fourteen separate instrumented builds compared whole streams, not just
final distances: before/after Thorn with GCC and Clang for both policies,
plus Rust with and without adaptive storage for all-unsettled with cache,
strict with cache and strict without. On this fixture every push/pop,
distance and node matched byte for byte within each policy. SHA-256 over
little-endian `(is_push << 63) | (distance << 32) | node` as 64-bit words:

- All: `bb2e389668f29115b365ca96a01aea99329cd3f2dcd12ea64421a2abe4473fcf`.
- Strict: `0cbc703d5b1e4d765c300a28b91ba0b0b700ae2affb4172c1f1f6a106c6656d8`.

## Measurements

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7, rustc 1.92.0.
Times include process launch and file I/O. One warm-up per variant then
balanced, interleaved rounds. Medians below; intervals are 95% percentile
bootstrap intervals on the median **paired** wall-time ratio (4,000
resamples), not ratios of the displayed medians. Lower is better.

| Program | CPU 8 ms | Peak KiB | CPU 7 ms | Peak KiB |
|---|---:|---:|---:|---:|
| GCC Thorn before | 230.92 | 13,548 | 230.01 | 13,548 |
| GCC Thorn after | 91.85 | 13,804 | 91.01 | 13,808 |
| Clang Thorn before | 224.97 | 13,688 | 229.19 | 13,688 |
| Clang Thorn after | 86.25 | 13,946 | 86.43 | 13,946 |
| Rust | 110.44 | 8,848 | 108.10 | 8,848 |
| C++ | 134.44 | 8,352 | 137.82 | 8,352 |

| Paired time ratio [95% interval] (wins) | CPU 8, 48 rounds | CPU 7, 36 rounds |
|---|---:|---:|
| GCC after / before | 0.396 [0.387, 0.408] (45/48) | 0.400 [0.388, 0.406] (36/36) |
| Clang after / before | 0.386 [0.379, 0.393] (46/48) | 0.384 [0.377, 0.393] (36/36) |
| GCC after / Rust | 0.833 [0.816, 0.848] (41/48) | 0.843 [0.825, 0.865] (35/36) |
| Clang after / Rust | 0.785 [0.769, 0.799] (46/48) | 0.802 [0.787, 0.810] (34/36) |
| GCC after / C++ | 0.679 [0.670, 0.690] (45/48) | 0.673 [0.649, 0.691] (36/36) |

That is about **60% less time** under GCC, not less memory. Peak RSS
rose by 256–260 KiB and remains about 56% above Rust. It includes the
retained result arrays. The executable text reported by `size` grew
from 22,854 to 25,230 bytes (GCC) and 21,355 to 23,523 bytes (Clang).

Separate clock-only runs put reading and graph construction at 7.86 ms
before and 8.18 ms after with GCC, and queries at 214.05 and 79.74
ms. Stock Rust measured 8.31 and 95.33 ms. These probes bracket the
query loop, include output handling, and are not the whole-process runs
above. The private Thorn probes use a single generated C file rather
than the driver’s normal two-unit build. Thorn parses all integers up
front; Rust reads query integers in the loop. The difference is in
queue work, not input parsing.

### Private controls

First change only queue policy and source caching in private copies, not
the storage. Ten rounds, median milliseconds:

| Policy | Source cache | GCC Thorn before | Rust |
|---|---|---:|---:|
| All unsettled | Yes | 219.23 | 251.77 |
| All unsettled | No | 221.53 | 234.52 |
| Strict improvements | Yes | 101.17 | 109.31 |
| Strict improvements | No | 100.18 | 105.26 |

Then give Rust equivalent storage as well. Same low bits and masks,
`Vec<Vec<u16>>`, `Vec<u32>` for copies and an ordinary `BinaryHeap`
fallback. The eager control tries on the very first pop and does not
switch back for small refills. Thirty rounds:

| Policy and cache | GCC Thorn after | Rust stock storage | Rust adaptive | Rust eager |
|---|---:|---:|---:|---:|
| All, cached | 90.02 | 264.08 | 93.09 | 85.41 |
| Strict, cached | 64.97 | 112.55 | 67.36 | 62.03 |
| Strict, uncached | 65.19 | 108.46 | 71.41 | 61.38 |

Rust with strict relaxation and the adaptive queue beat the unchanged
Thorn program. Even with matching queue policies, eager Rust had lower
medians, at the cost of giving up the protection for cold queues.

This is a win over the repository programs on their specified input,
not a general claim that Rust or C++ cannot do as well. Even when queue
events match, parsers, distance arrays and allocation strategies differ.
Switching to strict updates in the benchmark itself would be a separate
change, not part of the measured improvement.

### Counterexamples and costs

We varied the large graph in private copies and used its first four
queries. Measured 48 rounds for ×10,000,000, ×100 and sparse; 12 for the
rest, seeds 2180–2187 in table order. All 13 executables agreed with
the Python reference on every case. Times in milliseconds.

| Variant | GCC before | GCC after | Clang before | Clang after | Rust | GCC paired after / before |
|---|---:|---:|---:|---:|---:|---:|
| All weights 0 | 53.55 | 22.18 | 50.72 | 22.19 | 21.31 | 0.4223 [0.4047, 0.4361] |
| Weight mod 8 | 53.86 | 24.73 | 50.60 | 23.91 | 31.55 | 0.4661 [0.4531, 0.4763] |
| Weight × 10,000,000 | 81.53 | 79.67 | 75.16 | 77.52 | 33.18 | 0.9869 [0.9729, 1.0005] |
| Weight × 100 | 53.36 | 54.58 | 52.90 | 52.81 | 31.64 | 1.0182 [0.9924, 1.0299] |
| Weight × 2 | 50.99 | 44.12 | 49.70 | 41.81 | 30.69 | 0.8662 [0.8573, 0.878] |
| First 24,000 edges | 9.39 | 9.63 | 9.43 | 9.62 | 9.32 | 1.0236 [1.0187, 1.0323] |
| First source repeated | 19.65 | 12.91 | 20.05 | 13.29 | 30.48 | 0.6809 [0.6408, 0.7135] |
| New graph | 44.52 | 22.77 | 43.13 | 23.12 | 29.25 | 0.5213 [0.5031, 0.5428] |

Very wide weights cause immediate widening. At ×100 the preflight
rejects all four searches; the sparse graph never qualifies and gets
slightly slower (GCC +2.4%, Clang +1.7%). At ×2 every search activates
and restores with 42,905–72,009 entries. It still improves, but loses
to Rust. Repeating the first source preserves the destinations; only
Thorn reuses results. The new graph uses 20,000 vertices and 80,000
undirected edges. Each edge draws two endpoints uniformly from 1–20,000
and a weight from 1–256 using Python `random.Random(2076).randint`.

We also measured private queue-only programs. Times below include all
repetitions, in ms. Percentages are paired changes with intervals;
positive means slower. These cases are **not** among the other 37.

| Workload | GCC before → after | GCC change | Clang before → after | Clang change |
|---|---:|---:|---:|---:|
| Cold 16K × 64 | 6.04 → 6.70 | +10.5% [+8.4%, +15.1%] | 5.98 → 5.94 | -0.4% [-2.8%, +1.6%] |
| Later key | 43.67 → 43.65 | -0.3% [-1.4%, +3.4%] | 42.34 → 42.97 | +0.9% [-5.0%, +4.6%] |
| Earlier key | 44.08 → 13.04 | -70.5% [-71.8%, -69.1%] | 41.99 → 12.01 | -71.7% [-73.9%, -70.7%] |
| 16,384 then singletons | 4.19 → 4.13 | -1.0% [-2.1%, +0.2%] | 3.32 → 3.75 | +14.4% [+11.9%, +15.3%] |
| Wide tie field | 42.78 → 43.19 | +0.5% [-0.2%, +2.0%] | 41.58 → 41.97 | +1.2% [+0.0%, +2.9%] |
| Wide from start | 65.71 → 64.42 | -1.4% [-3.0%, -0.2%] | 60.33 → 63.91 | +5.5% [+4.4%, +6.8%] |
| Widen at first pop | 65.52 → 63.02 | -2.9% [-4.9%, -1.6%] | 59.98 → 62.76 | +5.4% [+4.4%, +6.1%] |
| Full drain | 42.67 → 12.44 | -70.9% [-71.5%, -70.2%] | 41.11 → 11.60 | -71.6% [-71.9%, -71.3%] |
| 128 × 8,192 | 15.29 → 16.14 | +4.7% [+3.8%, +6.1%] | 15.06 → 15.78 | +5.5% [+3.1%, +7.7%] |
| 16,895 then singletons | 4.26 → 3.60 | -15.5% [-16.5%, -14.7%] | 3.44 → 3.20 | -6.1% [-9.3%, -4.4%] |
| Cold 64K × 16 | 6.76 → 7.46 | +9.9% [+5.8%, +11.9%] | 6.87 → 6.82 | -0.8% [-2.4%, +0.8%] |
| Later key at 512 | 22.26 → 19.47 | -13.1% [-14.7%, -9.7%] | 21.18 → 18.47 | -15.3% [-16.5%, -13.8%] |
| Earlier key at 512 | 22.19 → 19.25 | -13.7% [-15.3%, -10.0%] | 21.53 → 18.54 | -13.7% [-16.7%, -11.9%] |
| Widen at 512 | 32.70 → 26.21 | -19.9% [-20.6%, -18.6%] | 30.30 → 25.35 | -16.1% [-16.8%, -13.7%] |

For these checks, start with 65,536 pushes of
`(1 + i*379 % 4094, i*577 % 65536)` for zero-based i unless a different
count is shown. Drain completely and checksum the output; repeat eight
times unless noted. Cold runs discard after one pop. Insert the later,
earlier or wide pair `(4096,7)`, `(0,7)`, `(3000000000,7)` after pop 1
or 512 (four repetitions for the latter). Wide tie fields add `139*i`
to the second field; wide from start adds 3 billion. Singleton runs
drain once, then push and pop `(i % 4096,1)` 400,000 times. Seeds
2190–2203 in table order, 36 rounds for cold, singletons, wide tie,
wide from start and 128 entries; 16 for the rest.

The 512/128 guards replace an early version that migrated on the first
qualifying pop and stayed in buckets through sparse reuse. That version
cost about 68% on GCC cold 16K and 108% on the 16,384-then-singletons
case. The guards stop those cliffs, **not** all overhead. Even when
migration never happens, extra state and branches can hurt small,
sparse and one-pop workloads. Widening early can also lose on Clang.

A balanced recheck on CPU 7 (24 rounds, seeds 2160–2170) included
one private alternative: guard the ordinary path with the packed
array pointer, keeping the same migration and fallback policy. For
example, GCC cold went from 5.78 ms before to 6.42 ms with this
patch and 6.21 ms with the alternative. Clang singletons after the
16,384-entry drain went from 3.29 to 3.76 and 3.49 ms. But the
alternative pushed GCC 128-entry queues from 15.59 to 17.65 ms
instead of 16.35 ms, and Clang cold 64K from 6.57 to 6.98 ms instead
of 6.57 ms. The same recheck confirmed the Clang wide-key cost
(+6.4% from the start and +5.9% widening after one pop). For ×100
weights GCC measured 51.72 → 53.18 ms (1.0279 [0.9956, 1.0506]);
the alternative took 54.31 ms. It also lost on the original graph:
90.85 vs 85.41 ms with GCC, 85.11 vs 81.01 ms with Clang. It is not
part of the patch.

Target build time also increases. The primed runs have a compiled
runtime, not a cached program. Cold results have fewer samples and
wider uncertainty.

| Build | Rounds | Before ms | After ms | Paired ratio [95% interval] |
|---|---:|---:|---:|---:|
| GCC primed | 24 | 291.88 | 350.91 | 1.2021 [1.1678, 1.2560] |
| Clang primed | 24 | 306.28 | 362.62 | 1.1764 [1.1383, 1.2592] |
| GCC cold | 6 | 1,203.41 | 1,242.88 | 1.0547 [0.9981, 1.0802] |
| Clang cold | 6 | 1,010.01 | 1,016.39 | 1.0382 [1.0013, 1.0820] |

## Regression checks

A separate balanced run used the original 38 programs, GCC, a second
independent build of the same base, the candidate and Rust. All 2,280
output checks passed: two small cases plus a warm-up and 12 timed large
cases per executable. Another 228 checks covered Clang before/after on
all three cases. Only Shortest Paths changed generated C (both language
modes) or GCC/Clang loaded images (excluding the build ID).

| Geometric mean of per-program median ratios | Wall time | Peak RSS | Primed build |
|---|---:|---:|---:|
| Duplicate base / base, other 37 | 0.9993 | 1.0000 | 0.9951 |
| Candidate / base, other 37 | 0.9973 | 1.0000 | 0.9968 |
| Candidate / base, all 38 | 0.9738 | 1.0005 | 1.0020 |
| Candidate / Rust, all 38 | 0.7197 | 0.6773 | not measured |

Screening the other 37 for a paired or separate median increase above
3% vs the first base flagged Collatz time and seven build times: Reverse
Words, Anagrams, Expression Trees, Stack Machine, Edit Distance, MST
and Primality. No memory flags. A second run used 36 timed rounds and
12 builds per variant on these eight. Collatz went from 1.0212 paired
to 1.0013 [0.9894, 1.0101]. Only Expression Trees (1.0311) and MST
(1.0438) builds still flagged. On 28 more primed builds each, pinned
to one CPU, these were 0.9943 [0.9712, 1.0166] and 1.0015 [0.9792,
1.0130] respectively. No >3% regression confirmed in the other 37.

In the suite run, Shortest Paths went from 222.79 to 89.82 ms vs
105.30 ms for Rust (paired 0.8451 [0.8258, 0.8612], 12/12). Each
base had lower separate and paired medians than Rust on 37 tasks and
intervals entirely below parity on 33. The candidate's medians were
lower on 38, but **only 35 intervals** were entirely below parity.
Orders at 0.9741 [0.9628, 1.0179] (8/12), Matrix Multiply at 0.9829
[0.9313, 1.0569] (8/12) and Primality at 0.9676 [0.9463, 1.0103]
(9/12) were inconclusive. The short run, host variation and 38 comparisons
do not establish an across-the-board lead. Roman and Stack Machine,
for example, changed confidence categories with unchanged images.

[Golden](../../tests/run/pair_bins.th) and
[empty-queue](../../tests/panic/pair_bins_empty.th) fixtures cover both
sides of activation, tie order and multiplicity, sparse refills, signed
fields, restoration, widening, reset, drop and empty pop. GCC and Clang,
default and v1, agreed with the original compiler. The empty pop still
exits 101. Instrumenting the golden fixture confirmed eight activations
(seven at exactly 16,384 entries) and six restorations, including at zero
and 127 remaining entries. The paired 16,894 vs 16,895 cases differ in
whether they reach the activation boundary.

In private testing, 67 traces of pushes, pops, lengths and resets
(2,713,766 commands and 1,269,469 output lines per executable) matched
Python `heapq` in seven builds: GCC before and, in both modes, GCC,
Clang and GCC with ASan, UBSan and the debug allocator after. Inputs
included all 65,536 tie positions, 70,000 extra copies, changing
prefixes, signed extrema, restoration and both sides of the thresholds.
LeakSanitizer could not run under tracing. The full oracle passed after
disabling leak detection; address, undefined behavior and allocation
checks remained on for the instrumented builds.

An independent reviewer repeated the measurement with piped I/O on
CPU 6 (24 rounds): 222.51 → 89.86 ms vs Rust 108.01 and C++ 131.53.
GCC Thorn won 23/24 against each. Clang took 83.49 ms. With equivalent
storage and caching Rust took 92.48 ms for all unsettled and 68.27 ms
for strict improvements.

The reviewer checked 1,533,705 commands per executable in 12 builds.
A separate instrumented run verified 66,000 further qualifying pops
after a failed preflight and the sparse refill guard.
Formatting, strict Clippy, 231 workspace tests (one optional Zig/Node
test ignored), both golden sanitizer runs and the pinned-seed three-stage
bootstrap passed. The independent stage accepted 704 valid programs and
rejected 645 invalid ones. These are local Linux results, not a Windows
or macOS performance claim.

## Reproduction

Use the [scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard).
Large input SHA-256
`2e18ecca79eae5414bc3fb60a3512aaa33100f0ac13c1712b902234b357b27b4`.

```sh
compare -t 20 --rounds 48 --build-rounds 24 --seed 2111 --json path-gcc.json
THORN_CC=clang compare -t 20 --rounds 48 --build-rounds 24 --seed 2111 --json path-clang.json
compare --rounds 12 --build-rounds 6 --seed 20080 --json suite.json
```

These are independent checks, not an exact replay of the private order.
For these results, use release compilers, default `thorn build`, `rustc
--edition 2021 -C opt-level=3` and `g++ -O2 -std=c++17`. Time with the
scorecard's child timer through `wait4`, output check outside the timer.
Prime runtime caches, exclude the first build and clear the full-program
cache per build; cold runs also omit the runtime cache. Shuffle each
list once using Python `random.Random(seed)` for the warm-up, then repeatedly
shuffle it and its cyclic rotations, truncating the final block. Bootstrap
seed 8028 per ratio.

- CPU 8 seed 2111, CPU 7 seed 2131: GCC before/after, Clang
  before/after, Rust, C++. Primed/cold builds use the first four and
  seeds 20220/20320.
- Private matched controls: replace the visited test by strict relaxation
  and stale-key skipping or the reverse, keeping adjacency order, pair
  ordering and all queries. Cache complete distance arrays by source or
  recompute without a cache. Seed 201: base GCC, base Clang, Rust, C++,
  Rust all cached, all uncached and strict cached, base Thorn all
  uncached, strict cached and strict uncached. Seed 2075: candidate
  all cached, strict cached and strict uncached; Rust strict uncached,
  strict cached, all cached; Rust adaptive then eager in all cached,
  strict cached, strict uncached order for each group.
- Suite: 20080 plus task number; GCC base, duplicate base, candidate;
  add Rust after builds for timing. Clang check 20180 plus task number.
  Retest 20400 plus task number, no Rust. Pinned build retest: base and
  candidate on CPU 8, seed 20700 plus task number.
