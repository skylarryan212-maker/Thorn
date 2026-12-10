# Phase 3 run-time cost

Two questions: does the Phase 3 compiler slow down existing programs, and what do the v1 features
cost at run time compared with the v0 code they replace? Both are answered by
[bench/compare.py](../compare.py) with the raw rounds in [phase3-compare.json](phase3-compare.json)
and [phase3-compare-fixes.json](phase3-compare-fixes.json).

**Setup.** One Intel Core Ultra 7 265KF under Linux 7.0, GCC 15.2.0 as Thorn's C compiler. The
machine is shared, so every run was pinned to one core that was idle at the time
(`nice -n 10 taskset -c 5`), after the script's idle check (1–4% busy before each run, at most 10%
during any program). Times are whole processes, median of 11 rounds in a fresh random order
each round, after a warmup run that also checks that every build prints the same output. Process
start-up is about 2 ms of each time (01-fizzbuzz does almost nothing else), so ratios for the
shortest programs understate the difference in the work itself.

Compilers: `base` is main at `9be90f7`; `v0` and `v1` are this branch at `365d2b6`, without and with
`--v1`. The task inputs are the large inputs that `bench/gen_inputs.py` generates (the released
fixtures were not downloaded); `compare.py` makes them in memory. These numbers compare Thorn
with itself; [timings.md](timings.md) remains the comparison with other languages.

## Existing programs are not slower

All 22 benchmark solutions, compiled by main and by this branch:

| Measure | Geometric mean of the 22 median ratios |
|---|---:|
| branch v0 / main | 1.000 |
| branch v1 / main | 1.003 |
| branch v1 / branch v0 | 1.003 |

Every task is within 3.5% of main. For 19 of the 22, the program's own generated C is identical to
main's and only the runtime header differs; the other three return a parameter they changed, which
this branch moves instead of copying (commit `ada14f8`). The largest difference, 12-roman at
+3.2%, is in a 5 ms process with identical program code.

## What the v1 features cost

Six pairs in [bench/features](../features) print the same output, one written the v0 way and one the
v1 way. Each output was checked against a separate Python computation.

| Pair | v0 code | v1 code | main v0 ms | branch v0 ms | branch v1 ms | v1 / v0 |
|---|---|---|---:|---:|---:|---:|
| wrapping | 32-bit hash with `%4294967296` | `u32` with `*%` | 6.22 | 6.24 | 3.19 | **0.51** |
| small_results | sentinels in `int` | `i32!i32`, `u8!u8` and `?` | 10.77 | 10.71 | 6.59 | **0.62** |
| parse | `w.isdigit?int(w):0` | `int(w)??0` | 10.54 | 9.90 | 7.56 | **0.76** |
| results | sentinel `-1` through two calls | `int!str` and `?` through two calls | 3.00 | 3.01 | 2.91 | **0.97** |
| dispatch | branch on an operation code | list of function values | 5.31 | 5.29 | 5.31 | **1.00** |
| inplace | `xs=add(xs,v)` returning the list | `add(&xs,v)` | 173.20 | 1.56 | 1.62 | **1.04** |

- No feature is slower than the v0 code it replaces by more than the noise between rounds.
- `inplace` shows the largest change, and it is in v0: on main, a function that changes a list
  parameter and returns it copied the list on every call, so building 20,000 items was quadratic.
  This branch passes the caller's value in place when the caller assigns the result back to the
  same variable, so the v0 program is 111 times faster and as fast as v1's `&`.

## Two costs found and removed

The first measurement of these pairs found two hidden costs in the v1 prototype (commit
`338e520` removes both):

| Pair | v1 before (`cd3ac38`) ms | v1 after ms | after / before |
|---|---:|---:|---:|
| small_results | 58.51 | 6.70 | 0.115 |
| results | 11.95 | 2.90 | 0.243 |
| parse | 16.64 | 7.61 | 0.457 |
| dispatch, inplace, wrapping | | | 1.011, 1.007, 0.996 |

1. **The result tag stalled the CPU.** A result was `{ bool ok; union u; }`. With padding after the
   one-byte tag, GCC kept results in memory and read the tag back as part of a wider word: a
   store-forwarding stall on every call. The tag is now as wide as the payload's alignment, so the
   struct has no padding, keeps its size, and stays in registers.
2. **`??` built messages nobody read.** A failed conversion formatted and allocated its error
   message, which `??` then dropped. Under `??` the failing call now records only that it failed.
   Under `?` and `match`, which can read the message, nothing changed.

The disassembly showed the cause of the first; disabling vectorization showed that it was not a
difference in loop vectorization. The same check on enums, whose tag is also followed by padding,
found no such cost (within 3%), so enums are unchanged.

## Reproduce

```sh
cargo build --release
git worktree add ../thorn-main 9be90f7 && (cd ../thorn-main && cargo build --release)
nice -n 10 taskset -c 5 python bench/compare.py --baseline ../thorn-main/target/release/thorn \
  --output bench/.work/compare.json
# the fixes: build cd3ac38 the same way and add --baseline-v1 -p results -p parse ...
```
