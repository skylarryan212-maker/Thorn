# Install order: replay checked word IDs and cache heap prefixes

On the unchanged [Install order task](../../bench/tasks-phase4/33-topo),
GCC Thorn went from **79.21 to 52.69 ms**; the repository's optimized
Rust program took **60.45 ms** in the final comparison.
Peak program RSS and primed build time both fell. This is a compiler improvement on this workload. Rust can
still win with hand-written prefix keys, or on a different graph.

## Work check

Both programs register package names (including dependency-only names),
build a reverse adjacency list and an outstanding dependency count,
and pop the least ready name until the heap is empty. Duplicate edges
are counted, stored and removed individually. A separate Python
`heapq` traversal of the large input found 80,004 names on 80,004 lines,
160,520 edges including 25 duplicate mentions, 15,861 initially ready
(the maximum), 80,000 pops and 160,516 decrements. Four names remained
stuck. Both print the installed count, every max(1, installed // 20)-th
name starting with the first, then the stuck count if nonzero. Invalid
input is not a cross-language contract: e.g. Thorn's two-item unpack
rejects missing or extra colons, while Rust skips lines without a colon
and splits on the first colon.

The algorithms agree, but the work inside them differs. Rust borrows
names from stdin, gets or creates IDs in a single pass using
`HashMap::entry`, and carries the ID through the heap. Thorn first registers
the line's package and all dependency words, reads the package ID,
then splits and looks up every dependency again. It queues names alone
and looks each one up when it comes out. Counting **source** membership,
insertion and read operations gives 641,052 for Thorn versus 240,524 Rust
entry calls, not a count of physical hash probes. In a separate 18-round
diagnostic block, stock Rust took 53.43 ms. Making Rust repeat membership,
insertion and split/index work took 62.18 ms. Also using a name-only
heap with incremental initial pushes and looking up the ID on pop took
70.73 ms versus 72.77 ms stock Thorn. Much of the original gap was
therefore work the optimizer could remove, not inherently slow graph
arithmetic.

## What changes

- [Registration and replay](../../compiler/src/codegen/symbols.rs).
  Given a private string-to-integer map initialized empty once, match
  two adjacent loops over the same local's whitespace split. The first
  can prepend one local string. It must insert on first sight, assigning
  a pure scalar or list length, with only restricted list appends or
  checked counter updates after that. An optional lookup of the prepended
  key can sit between the loops. The second can observe the same binder
  only via point reads from that map. It cannot rebind it or exit early.
  Keep both loops and their effects in order. The first leaves the binder
  at the same final word the replay would (including empty splits).
  Other writes, map escapes, captures, order-sensitive uses, recovery
  and unproved patterns take the normal path.
- [Private index](../../compiler/src/codegen/symbols.c). Probe borrowed
  spans with the ordinary byte hash and exact equality. Store full
  signed values and owned immutable keys; reserve a separate empty-key
  slot. Grow with checked byte counts before exceeding 5/8 load. Allocate
  split words only on misses, recording the ID for **every** occurrence
  in a reusable per-line buffer. The second pass reads those IDs, without
  repeating the split. Ordinary point reads retain their missing-key
  panic. The large helper functions use the existing
  [build split](../../compiler/src/parts.rs) for parallel compilation.
- [String heaps](../../compiler/src/codegen/prefix_heap.c). Extend the
  [private heap proof](../../compiler/src/codegen/packed_heap.rs) to
  nonescaping string lists used only for empty resets, length/truth and
  heap push/pop. Cache the first eight bytes as a big-endian, zero-padded
  key; on equality do the full original byte comparison (including
  embedded NUL and prefix ties). Use a four-way heap with checked growth;
  prove the first child index is in range before multiplying. References
  move with their slots, are transferred out on pop or released on reset
  or exit. A heap slot now costs one extra 64-bit word.

Both specializations are disabled for freestanding targets, library
exports, breakpoints, private input-word storage, or any program with
a `no_alloc` function or task call. Task calls are checked across the
entire typed program before emission, not inferred from which functions
the emitter has already visited.

No task identifier, input size or expected result participates in these
decisions. The benchmark programs, fixtures, runtime header, compiler
flags, integer checks, list bounds and standard error behavior are
unchanged. The separate bootstrap runtime now uses the standard wording
for an empty heap, described below.

## Measurements

Base `523275973dc27f88b3770cd28b0dcba00c2e58a6`. The first measurements
use tree `326e6f96b71beaefe4b0b29f558fc9425138486f`. Review added the
whole-program task exclusion, a regression test and the standalone
panic correction (tree `827ff276275376cace60f3f5b5912314b96dc2c2`). Linux x86-64, AMD EPYC 9V74, GCC 14.2 or Clang 19.1,
stock `thorn build`, Rust 1.92.0 (`--edition 2021 -C opt-level=3`).
Native parent timing from fork through wait4 includes startup and
file I/O. Builds on CPUs 5–8, executions on CPU 8, one warm-up, then
shuffled balanced rotations of before, the identical before executable
again, after and Rust. Medians on the large official input:

| Block | Rounds | Before ms | After ms | Rust ms | After faster than Rust |
|---|---:|---:|---:|---:|---:|
| GCC | 32 | 75.597 | 50.719 | 54.881 | 26/32 |
| GCC repeat | 36 | 70.919 | 45.977 | 51.583 | 35/36 |
| Clang | 32 | 76.818 | 47.371 | 53.355 | 31/32 |

Medians of paired after/Rust ratios, not ratios of medians: GCC 0.8924
[0.8675, 0.9340], GCC repeat 0.8941 [0.8701, 0.9159], Clang 0.8711
[0.8603, 0.8958]. Descriptive 95% paired bootstrap intervals, 3,000
resamples, not corrected for selection. Initial baseline/duplicate
medians were 0.9958 for GCC and 0.9979 for Clang.

| Toolchain | Peak RSS KiB before → after | Rust KiB | Primed build ms before → after |
|---|---:|---:|---:|
| GCC | 16,568 → 14,924 | 15,040 | 329.52 → 279.34 |
| Clang | 16,712 → 15,060 | 15,040 | 358.26 → 319.98 |

Each primed build block used 12 rounds, a separate runtime cache per
arm and an empty executable cache before each build. Not a cold build.
The first version compiled the extra helpers in the main unit; that
cost about 81 ms GCC and 57 ms Clang compared with stock. Splitting
them off trades some of that prototype's runtime lead for shorter builds.

### Final post-review rerun

We rebuilt the reviewed tree from a clean copy. With the official inputs
and toolchain versions unchanged, 24 more paired rounds (nine primed
builds per arm) yielded these medians:

| Toolchain | Before → after ms | Rust ms | Peak KiB before → after | Rust KiB | Build ms before → after |
|---|---:|---:|---:|---:|---:|
| GCC | 79.210 → 52.693 | 60.453 | 16,570 → 14,924 | 15,036 | 331.24 → 281.26 |
| Clang | 79.439 → 48.297 | 54.820 | 16,712 → 15,064 | 15,040 | 354.14 → 311.47 |

In each block Thorn beat stock Rust in 22/24 rounds and the old Thorn
in all 24. Paired after/Rust ratios were 0.8664 [0.8499, 0.8995] for
GCC and 0.8805 [0.8530, 0.9141] for Clang. The duplicate baseline
ratios were 0.9980 and 0.9910. Compare arms **within** a block:
absolute Rust times moved too.

## Controls and limits

In one separate 35-round block, all seven variants matched all three
official outputs byte-for-byte. GCC Thorn took 46.409 ms, Clang Thorn
45.788 ms, Rust 53.932 ms and C++ (`g++ -O2 -std=c++17`) 73.072 ms.
The GCC build beat stock Rust 32/35 times. The remaining three were
private Rust controls, compiled exactly as stock:

| Rust control | Median ms | GCC Thorn faster |
|---|---:|---:|
| Replay IDs, four-way prefix heap of names, relookup on pop | 56.610 | 33/35 |
| Stock one-pass entry loop and name+ID heap, add prefix | 43.818 | 10/35 |
| Same one-pass variant with a four-way heap | 44.335 | 6/35 |

Replay matches the optimized operation sequence more closely, though
Rust still borrows strings and uses its own hash table. Carrying an ID
in each heap entry avoids the lookup on pop. **Hand-tuned Rust with
that advantage and a cached prefix still wins here.**

Five additional generated graph shapes, 18 rounds per row and toolchain.
The shared-prefix case adds `commonprefix` to every official name.
The remaining cases use 80,000 distinct five-letter words (base 26,
low digit first) in a chain, as independent packages, as dependencies
of a single extra root, or in one cycle with doubled edges.

| Shape | GCC before → after, ms | Rust, ms | Clang before → after, ms | Rust, ms |
|---|---:|---:|---:|---:|
| Shared prefix | 79.99 → 63.18 | 62.57 | 84.56 → 66.76 | 68.10 |
| Chain | 19.45 → 18.68 | 17.01 | 20.39 → 19.98 | 17.87 |
| All ready | 30.02 → 21.43 | 33.84 | 31.59 → 23.74 | 35.48 |
| One large row | 45.87 → 30.43 | 40.76 | 42.05 → 27.51 | 38.51 |
| Doubled cycle | 20.32 → 17.34 | 20.54 | 20.92 → 18.16 | 21.00 |

A chain remains slower than Rust. Large ready sets take more space per
heap item, and the replay buffer scales with the longest row. The one
large row raised peak RSS 18,884 → 19,324 KiB with GCC and 19,020 →
19,464 KiB with Clang. The other four shapes used less than stock Thorn.

## Regression checks

- A full GCC screen of all 38 programs **before** the helper split ran
  12 timed rounds and six primed build rounds with duplicate baseline.
  On the other 37, geometric mean ratios after/before were 1.0016
  runtime, 1.0000 RSS and 0.9978 primed builds. After the helper split,
  every non-target was checked against stock: v0 and v1 generated C
  matched, as did all 37 GCC and 37 Clang load images (GNU objcopy
  binary output excluding the build ID), with 444 verified executions.
  The two non-target point slowdowns above 3% did not repeat. With the
  helper split Roman ran at 0.9895× stock and Primes built at 0.9786×
  in 36 execution and 15 build rounds. A final post-review check
  matched all 38 pre-review C outputs in v0 and v1 and all 76 GCC
  and Clang load images, with another 228 verified executions.
  No suite-wide win count inferred.
- A private copy changed only the output stride to one. We checked the full
  order with an independent Python heap oracle on 108 inputs (three
  official, five large variants, 90 seeded random and ten edge cases).
  Both stock and changed compilers, GCC and Clang, v0 and v1: 864/864
  exact outputs. All 16 comparisons for malformed lines matched stock
  output, diagnostics and exit 101. Includes duplicate declarations,
  dependency-only names, empty names, embedded NUL, Unicode, cycles,
  repeated whitespace and long prefix ties.
- Independent review checked 272 stock-versus-optimized oracle pairs,
  48 error/fallback pairs and 68 debug-allocation cases. The task-call
  counterexample reproduced with the earlier compiler and now emits
  neither specialization.
- Formatting, Clippy with warnings denied, and 214 workspace tests
  passed, including the 708-case golden harness. The harness also
  passed separately with GCC ASan + UBSan (leak detection off) and
  UBSan only, both with float-cast-overflow and no recovery.
  An earlier high-concurrency run lost a debug-allocation subprocess
  on the unrelated `shared_string_append` case. It passed on the
  final three-CPU run and both sanitizer runs. An isolated check
  matched stock and final generated C, debug load image and output in
  both modes, each using 295,040 KiB. The earlier exit cause is unknown.
- Pinned standalone stages 1–3 produced identical C and CLI bytes.
  The existing bootstrap used “heappop from an empty list” instead of
  the standard “pop from an empty heap”. The new panic fixture failed
  in both modes before the one-line [message fix](../../bootstrap/values.h);
  with the fix all five new cases passed the corpus adapter in v0 and
  v1, and all six stage-2 official examples passed. Review also checked
  136 standalone oracle cases. In a separate check, an empty list followed
  by `if h:print(h.heappop)` before the first `h.heappush("x")` still
  needs the element type established first in the independent compiler.
  Both standalone versions rejected the untyped case in both modes; both
  standard versions accepted it. No new inference support is claimed.
  These are targeted checks, not a full bootstrap,
  browser, macOS or Windows run; the standalone compiler does not gain
  the two new optimizations.

## Reproduce

Use the [repository scorecard setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with this change and the base above in separate directories. SHA-256
of `33-topo/tests/3.in`:
`3c05cfa19c2c78d5b3bf4ef89e1ed5f1f1e32e23d15869aa0dab4453006c5370`.

```sh
compare -t 33 --rounds 24 --build-rounds 9 --seed 188138 --json final.json
THORN_CC=clang compare -t 33 --rounds 24 --build-rounds 9 --seed 188138 --json finalclang.json
compare -t 33 --rounds 32 --build-rounds 12 --seed 188138 --json focus.json
compare -t 33 --rounds 36 --build-rounds 15 --seed 188138 --json repeat.json
THORN_CC=clang compare -t 33 --rounds 32 --build-rounds 12 --seed 188138 --json clang.json
compare --rounds 12 --build-rounds 6 --seed 188105 --json suite.json
```

These reproduce the comparison, not the exact rotation schedule. For
the hand-written Rust control, prefix each queue key with
`u64::from_be_bytes` of up to eight name bytes padded on the right with
zeros. Keep the original name as the next comparison key. For four-way
storage, push initial names into a vector, descend through the least of
up to four children, then sift the last slot back up. For replay, retain
the borrowed-name map, record the ID of every word on the first pass,
look up the header separately, and append edges on a second pass over
those IDs. Queue only the prefix and name and look up each popped name.
