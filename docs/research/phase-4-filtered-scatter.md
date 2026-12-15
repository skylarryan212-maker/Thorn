# Maze: collect first visits in checked batches

On the repository's [Maze program](../../bench/tasks-phase4/30-maze),
the same Thorn source took **30.890 ms instead of 61.033 ms** on
Linux/GCC. Repository Rust took **46.413 ms**, G++ **49.793 ms**.
A safe Rust version written by hand to perform a similar update in
preallocated storage won at **26.388 ms**. Thorn's gain is automatic
on this pattern, not a general lead over Rust.

## Are these doing the same work?

All three official solutions perform breadth-first search from S.
Visit up, down, left, right, with no wrap at edges, skipping previously
visited cells and walls. Record distance before appending the first
visit, exhaust the FIFO even after reaching the targets, then print
target distances in row order and the reachable count. The official
grid is ASCII, so UTF-8 byte and scalar positions coincide.

Rust and C++ reserve capacity for every cell in a machine-word queue.
Thorn grows a private queue (1,574,803 slots at the end here), using
32-bit indices and distances where representable. It uses -1 for
missing neighbors. The previous compiler already evaluated the four
candidates into a stack array, not a new heap list per cell. The cost
here was in processing candidates individually, including the branches
and checked accesses.

The large case is 1,500 × 1,500 with 766,225 walls and 30 targets.
A separate Python deque implementation counted 1,422,318 visits,
5,685,922 in-bounds directions and 3,271,967 logical wall tests.
Outside the timings, the entire distance array and ordered queue
matched the oracle in **both** Thorn versions, both official peers
and both Rust controls on all three cases. The new path handled
1,422,195 batches on the large case. These are matching search
results and order, not identical machine instructions: in particular
the new path can read a byte even when the cell is already marked.

## What the compiler changed

[The hosted C backend](../../compiler/src/codegen/scatter.rs) recognizes
this operation on two distinct, private [integer lists](../../compiler/src/codegen/narrow.rs):

```text
for i in [candidate, ...]:
    if i >= 0 && marks[i] < 0 && tags[i] != "x":
        marks[i] = marks[source] + step
        queue.push(i)
```

The last condition can be omitted or use equality. It must compare
one character of a string to a literal ASCII byte. The batch contains
2–8 integer expressions. Evaluation happens once, in order, before
any guard or assignment. No assumption about the grid, neighbor count,
names, inputs or uniqueness of indices enters the compiler.

- Both lists must still use contiguous narrow storage, not a row
  projection. The queue needs enough spare slots for **every** candidate.
  All nonnegative candidates must fit the mark table, whose length must
  fit a signed 32-bit index. Any filter string must be known ASCII and
  cover the table.
- The source index must already select a nonnegative mark. This proves
  the loop cannot overwrite it. A nonnegative literal increment must fit
  with that mark. Negative candidates can now safely point at this same
  occupied slot: they never enqueue.
- Handle candidates sequentially, selecting the old or new mark, writing
  the candidate to the next spare slot and advancing the tail only when
  accepted. Duplicates observe prior writes. Unaccepted slots beyond the
  final length remain invisible. Keep the last original loop variable.
- Otherwise execute the original loop, including its checked arithmetic,
  short-circuiting, negative indexing, Unicode semantics, growth, widening
  and first error. No new flags, unsafe source operations or runtime ABI.

## Measurements

Baseline `9d6242f58e4ee51bbaff545965e02433ba248734`. Linux x86-64,
AMD EPYC 9V74, GCC/G++ 14.2, Clang 19.1.7 and rustc 1.92.0. Unchanged
programs built with release `thorn build`, Rust edition 2021
`-C opt-level=3`, G++ `-O2 -std=c++17`. One CPU, fresh processes,
one warm-up per arm, randomized balanced rotations. Wall time includes
startup and I/O. Every output checked. RSS from `wait4`. Ratios below
are medians of paired wall times, with percentile 95% intervals from
3,000 paired resamples, not ratios of the displayed medians.

| Block | Before ms | After ms | Rust ms | After / before | After / Rust | Wins vs Rust |
|---|---:|---:|---:|---:|---:|---:|
| GCC, 48 | 61.033 | 30.890 | 46.413 | 0.496 [0.485, 0.507] | 0.657 [0.638, 0.670] | 48/48 |
| GCC, another 32 | 62.985 | 32.146 | 46.796 | 0.503 [0.491, 0.540] | 0.681 [0.659, 0.710] | 31/32 |
| Clang, same 48 | 56.650 | 32.587 | 46.413 | 0.577 [0.567, 0.588] | 0.696 [0.689, 0.713] | 47/48 |

GCC peak RSS was essentially flat (23,568 → 23,564 KiB); Clang stayed
at 23,708 KiB. Rust used 25,232 KiB and C++ 28,272 KiB.
Primed builds (runtime cached, executable not cached) cost more:
GCC medians **187.25 → 203.96 ms** over 15 rounds and Clang
**240.22 → 258.90 ms** over 12. Median paired increases were
16.71 and 12.59 ms respectively. Execution in those separate blocks
still beat stock Rust in 12/12 GCC pairs and 15/16 Clang pairs.

### Additional controls, not changes to the scorecard

In the same 48-round block, two private Rust programs kept the official
parser, output and traversal order. Both restrict cell IDs to signed
32-bit range on these inputs.

- Use a growing i32 queue, signed 64-bit calculations, the same four
  sentinels, safe indexing and checked distance addition: **45.950 ms**.
- Use a zeroed i32 queue of `h*w+4` slots, head and tail counters and
  the current cell for excluded neighbors. Read the distance and tag,
  write `select_unpredictable(take, d, old)`, write the candidate at
  the tail and advance by 0 or 1: **26.388 ms**. Thorn/tuned Rust
  was 1.171 [1.126, 1.193]. Both controls used 19,728 KiB.

On other grids **Rust still wins** when the decisions are predictable.
These were 16 more GCC rounds per input, 1,023 rows × 1,399 columns,
start at top left and targets at top right and bottom right. Rust
and C++ agreed on the reference outputs. For the corridor, odd rows
are walls except for an alternating gap, starting on the right. For
the random case use Python `Random(30153).choices([35,46],weights=[26,74],
k=1399*1023)` as bytes, clearing the first row before placing S and T.

| Grid | Reached | Before ms | After ms | Rust ms | Tuned Rust ms |
|---|---:|---:|---:|---:|---:|
| Open | 1,431,177 | 26.814 | 23.374 | 15.026 | 19.657 |
| Corridor | 716,799 | 15.258 | 13.863 | 8.084 | 12.610 |
| Random | 1,050,964 | 36.270 | 18.305 | 26.318 | 15.590 |
| Only the two exits from S blocked | 1 | 4.062 | 4.018 | 3.173 | 3.261 |

## Regression checks

- A 38-program GCC screen used a stock executable twice (a noise
  control), this change and stock Rust. Small, medium, a large warm-up
  and 12 timed large runs per arm gave 2,280 checked outputs. Another
  228 Clang outputs passed. Only Maze changed emitted C in either
  language mode, and only Maze changed the GCC or Clang load image
  (GNU objcopy binary excluding the build ID).
- Across the other 37 programs, geometric mean after/before ratios of
  medians were 1.0004 elapsed, 1.0000 RSS and 1.0018 primed build.
  Repeated the eight non-target cases flagged above 3% on any metric
  with 24 paired runs and nine primed builds. Only Caesar still
  showed a point estimate over 3% (+4.7%, interval +2.5% to +13.2%).
  A further 160 balanced rotations of both before/after pairs gave
  1.556 → 1.561 and 1.566 → 1.558 ms. All four load images matched.
  No repeatable regression above 3% on the other 37 was confirmed.
- Paired point estimates below Rust moved from 27 to 29 of 38; the
  count whose interval ended below 1 moved from 25 to 26 (4,000
  resamples). **Only Maze is a new code win.** Roman crossed on
  identical code and its interval overlaps 1. These are repository
  comparisons, not 38 implementations with identical algorithms.
- The generated-grid check compared 900 complete queue/distance traces
  against Python on 180 more grids. Only the two Thorn builds were
  used for the 36 Unicode-enabled cases; C++ was also excluded for CRLF as
  its line reader retains the carriage return.
- A separate non-grid oracle checked 2,500 batches including repeats,
  negative sentinels, insufficient queue capacity, wide values,
  negative sources and Unicode. Nine more cases checked exact status,
  stdout and stderr including unobserved invalid sources, short filters
  and arithmetic errors. Both modes with GCC and Clang, before and
  after, plus an instrumented build agreed.
- All 216 workspace tests, formatting, strict Clippy, golden tests
  under ASan+UBSan and separately UBSan passed (including the
  allocator checker on the smaller inputs).
  Three bootstrap stages from the pinned seed agreed on C and CLI
  hashes. Stage 2 ran the new positive and panic fixtures and all
  Maze inputs in both modes. These are Linux results, not native
  Windows or macOS timing claims.
- An independent check covered 3,726 other batches (sizes 2–8,
  including steps 0 and INT32_MAX), 208 checked failures, 77 more
  grids plus the three official cases, 39 rejected shapes and a v1
  header with side effects. It reproduced the official load images
  and the 74 unchanged non-target C outputs.

## Reproduce

Use the [two-checkout setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the baseline above. SHA-256 of `bench/tasks-phase4/30-maze/tests/3.in`:
`151859c9ba81a77dbabbfe7d6cad3b271ebbe7f40eefecca7a8647dead55a24a`.

```sh
compare -t 30 --rounds 48 --build-rounds 15 --seed 30021 --json maze.json
THORN_CC=clang compare -t 30 --rounds 48 --build-rounds 12 --seed 30108 --json clang.json
compare --rounds 12 --build-rounds 3 --seed 30101 --json suite.json
```

These independently check the comparison, not the private controls
or the exact order. For the first timed block, shuffle rotations of
the eight arms together: after, before, Rust, C++, growing Rust,
tuned Rust, Clang after and Clang before. For the second, shuffle
rotations of after, before, Rust and tuned Rust (seed 30022).
