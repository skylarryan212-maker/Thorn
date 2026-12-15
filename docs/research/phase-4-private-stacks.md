# Checked private integer stacks: Stack Machine

The [Stack Machine benchmark](../../bench/tasks-phase4/23-vm) spent much of
its time repeatedly pushing, popping and indexing private integer stacks.
GCC left calls to small helpers in its dispatch loop. The runtime now
inlines their fast paths and keeps checked growth arithmetic out of line.
It still checks each access: for a nonnegative index only the upper bound
can fail; for a negative index adding the nonnegative length cannot overflow
and the result is already below the length, so only the lower bound can fail.
Panic messages still report the original index and source line.
No benchmark, compiler selection rule, language behavior or flag changed.

## Scope and measurements

The measured baseline was `683108de5f33979c7d8c3fdccef4e3fb98529e14`.
The candidate on that base was Git tree `ea378599399bfb9ad32acba2af70af332f37073a`
(runtime blob `e6c430c25233d8f03482c08e1c507fd5df5f86ec`). The same runtime
and fixtures applied to `8796325b` give tree `49ab1d35a5e43a85901989c3b570f226546b064d`
before adding this report and its link. Compiler sources, runtime, manifests
and the benchmark suite did not change between the two bases.

Linux x86-64, AMD EPYC 9V74, GCC 14.2 (`thorn build`, release `-O2`,
`-std=gnu11 -w -ffp-contract=off`), rustc 1.92.0 (`--edition 2021 -C opt-level=3`).
Both implementations execute the same instructions with matching results on
all three inputs (49; 383,530; 35,819,768 steps). Their representations
differ: Rust uses an enum vector and reserves 64 stack slots; Thorn uses
parallel opcode and operand lists and checked integer operations.
Large input SHA-256: `f9091f3980e8a70461137fc446046ae6314e4bdf0fd2d1d53dcb945257228a96`.

Whole-process median wall time (ms), large input, including startup and I/O.
Each block had a warm-up followed by shuffled balanced rotations of baseline,
the **same** baseline executable again, candidate and Rust. A small native
parent timed fork through wait4, recorded peak RSS and checked output after
each run. Builds used CPUs 5–8; timed runs were pinned to CPU 8.

| Block | Rounds | Before | After | Rust | After below Rust |
|---|---:|---:|---:|---:|---:|
| GCC focus | 44 | 139.214 | 63.101 | 67.196 | 39/44 |
| GCC full suite | 12 | 136.535 | 60.866 | 65.182 | 11/12 |
| GCC repeat | 12 | 137.186 | 61.675 | 65.656 | 12/12 |
| **GCC pooled** | **68** | **138.043** | **62.514** | **66.481** | **62/68** |
| Clang 19, separate | 24 | 91.158 | 86.570 | 65.727 | 0/24 |

The three GCC blocks had identical loadable images per variant. The candidate
took less time than the original in all 68 rounds. The paired median ratios
were 0.4508 vs the original (95% interval 0.4460–0.4549) and 0.9371 vs Rust
(0.9328–0.9486). Peak RSS stayed at 640 KiB for Thorn, versus 1,048 KiB
for Rust in the suite. Ratios use within-round pairs, not the quotient of
the displayed medians. Intervals use 5,000 bootstrap resamples of pairs;
these are descriptive, not adjusted for selection or multiple tests.

**Tradeoffs.** With a primed runtime and fresh program builds, 33 paired GCC
builds (12 + 6 + 15) went from 269.841 to 282.200 ms on this program:
about 12 ms extra, paired median +4.81% (95% interval +1.86% to +7.74%).
Windows Zig 0.17.1 / Clang 22.1.8 produced the same release executable
size (247,296 bytes), but the opt-in unoptimized development executable grew
from 977,408 to 1,005,056 bytes. Linux Clang improved but still trailed Rust.
This is not a claim about all backends or programs.

## Controls

- In the same 12-round 38-program run, Thorn had lower median time than Rust
  on 21 programs before and 22 after; at or below Rust on both time and peak RSS
  on 17 before and 18 after. Only Stack Machine switched. A separate initial
  11-round baseline scored 20 time wins; the extra baseline win in the paired
  run was matrix multiplication noise, not a second improvement.
- All 2,280 comparisons passed: four labels × 38 programs × (small, medium,
  large warm-up and 12 large timings), allowing trailing whitespace. The VM
  fixtures were also checked byte-for-byte. The other 37 programs had identical
  GCC loadable images (`objcopy -R .note.gnu.build-id -O binary`). All 76
  generated C bodies (38 each in v0 and v1) matched after removing only the
  embedded runtime header. Only Stack Machine selected private integer stacks.
- For those 37, geometric means of after/before per-program **absolute medians**
  were 0.99622 for wall time, 1.00001 for peak RSS and 0.99987 for primed
  builds. Paired slowdowns above 3% were rechecked: 36 rounds for reverse
  words and spiral, 15 builds for RLE, anagrams, spiral and log analyzer.
  No other slowdown was confirmed. This does not exclude small effects.
- Focused Linux checks covered both language modes, release, unoptimized
  and sanitizer builds (42 fixture checks), plus 514 differential operations
  (248 successes, 266 expected panics). Independent Windows checks included
  growing data and call stacks. Neither set is a Windows timing claim.

## Reproduce with the repository scorecard

Use separate clean baseline and candidate directories. From the candidate
checkout with the baseline built at `../before/target/release/thorn`, choose
idle CPUs appropriate for the host:

```sh
(cd ../before && cargo build --locked --release -p thorn)
cargo build --locked --release -p thorn -p thorn-scorecard
python3 bench/prepare_large.py
target/release/gen-inputs
sha256sum bench/tasks-phase4/23-vm/tests/3.in
export THORN_CC=gcc CXX=g++
compare() {
  taskset -c 5-8 target/release/scorecard --pin 8 --max-busy 20 \
    --thorn before=../before/target/release/thorn \
    --thorn after=target/release/thorn "$@"
}
compare -t 23 --rounds 44 --build-rounds 12 --seed 188128 --json vm.json
compare --rounds 12 --build-rounds 6 --seed 188105 --json suite.json
compare -t 23 --rounds 12 --build-rounds 15 --seed 188128 --json repeat.json
THORN_CC=clang compare -t 23 --rounds 24 --build-rounds 6 --seed 188128 --json clang.json
```

These commands independently check the effect rather than replay the exact
schedule: the stock scorecard includes C++ and randomizes each round. For the
paired protocol above, replace C++ with the identical baseline executable,
shuffle the four labels and the four cyclic rotations of that order per
block of four rounds (seed 188105 + task number). Use analogous three-way
rotations for the two separately built baseline controls and the candidate,
discarding only the executable cache between builds. Do not pool Clang with GCC.
