# Experiment: version a proven, fixed-bound numeric list loop

Status: opt-in compiler experiment on the portable C backend. Baseline: `b91b435`.
No syntax, runtime representation or default behavior changes. This is not a
general bounds-check elimination pass and is not a claim about all Thorn programs.

## What changes

A loop repeatedly reading and writing elements (including numeric fields of
unmanaged records) in a single local list may receive two variants. The compiler
must first prove all its subscripts are unmodified range counters that traverse
nonnegative indexes below known, exclusive upper bounds. At entry it checks that
the list exists, has sufficient length, and has exactly one owner. On success,
direct element addresses replace checks and detach-on-write helpers inside the
loop. On failure, the original loop executes, including all checks and ordinary
copy-on-write. A shared list is *not* detached simply to enter the fast path.

For example, `for i in range(3):a[i]=a[i]+a[i]` has one scalar assignment and
three provable list accesses. Aliasing `b=a` beforehand preserves the original
snapshot through the ordinary path. If the list is short, the ordinary code
traps at the original element and line, rather than prematurely during dispatch.

The outer header is evaluated once and checked arithmetic is emitted as before.
A dynamic outer repetition count is permitted when all subscripts are bounded by
nested qualifying ranges. Nested induction-variable reuse, rebinding an active
bounded counter, unknown calls, managed elements, changing list shape, list
escapes, inout functions and non-proven indices are all intentionally outside
the proof. A node budget limits region duplication; nested versioning within a
chosen region is disabled. This can still increase generated C and binary size.

## Initial measured result

Same unchanged Thorn source, stock versus this opt-in compiler, same native GCC
release optimization. Times are median wall time (not compiler build time):

| Workload | Stock | Opt-in | Speedup |
| --- | ---: | ---: | ---: |
| N-body, 200,000 steps | 19.396 ms | 14.962 ms | 1.30x |
| Eight-channel integer meter, 500,000 ticks | 21.427 ms | 11.672 ms | 1.84x |

The meter is an independently written integer workload with a different layout,
nonzero lower bound and per-channel checksum/state. It is not a second copy of
the floating-point N-body program. Fallback, exact output and full-state controls
were exercised separately; no timing gain is claimed for the fallback. Measures
are Linux only. They do not establish language-wide speedups, a smaller process,
or an advantage over optimized Rust for either task.

GNU `size -A` on these exact ELF files shows a cost: N-body's executable
`.text` grew from 8,464 to 11,015 bytes and the meter's from 5,495 to 5,751.
The meter variant with a dynamic channel bound had 5,495 bytes in both builds.
This is machine instruction size, not whole-file size or process memory.

## Reproduce / review

GNU-compatible C compiler and Rust with Cargo required. Run from the repository
root on this branch. Use the same emitted C compiler and flags for both versions:

```sh
python bench/prepare_large.py
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace
cargo test --locked --workspace --features experimental-guarded-loops
cargo run --release -- emit-c --v1 bench/tasks/22-nbody/sol.th -o /tmp/baseline.c
cargo run --release --features experimental-guarded-loops -- emit-c --v1 bench/tasks/22-nbody/sol.th -o /tmp/guarded.c
gcc -std=c11 -O2 -DNDEBUG /tmp/baseline.c -lm -o /tmp/baseline
gcc -std=c11 -O2 -DNDEBUG /tmp/guarded.c -lm -o /tmp/guarded
```

Use separate release build directories if timing the Thorn compiler itself.
Compile both native programs before measuring, use identical inputs, warm up,
alternate run order, report dispersion, and **compare the output for every run**.
The feature changes v1 output only; v0 and a compiler built without the feature
continue to use the existing path. Default promotion would need independent
review of the proof, representative regressions (especially code size and
compile time), and cross-platform evidence.
