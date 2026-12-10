# Phase 3: concurrency

**Status: a design with one measurement behind it, not a prototype.** v1 has no threads, and spec v1
does not mention concurrency. This record fixes what the memory model must guarantee so that
concurrency can be added without redesign (Phase 7 starts with concurrent servers). It also
records the measurement that chooses how reference counts work across threads.

## Decisions

1. **Freedom from data races comes from value semantics.** Values never alias, so two threads can
   never change one value. A value sent to another task is shared read-only through its reference
   count, and a task that changes its copy gets its own copy first, by the same copy-on-write that
   single-threaded code uses. Safe code needs no locks and no borrow checker to be free of races.
2. **Reference counts stay plain for values that only one thread can see.** When a value crosses to
   another thread, the runtime marks it and everything it holds as shared. Only shared values pay
   for atomic updates. This is Lean 4's design.
3. **Shared mutable state is explicit and comes later**: atomic integers, a lock-guarded cell and
   channels. They are the reference types that [phase-3-memory.md](phase-3-memory.md) defers, and
   the only way for two tasks to see the same changing value.

## The measurement: what thread-safe counting costs

Every count update in the 22 benchmark programs' generated C was rewritten two ways by
[data/rc-variants.pl](data/rc-variants.pl), then timed against the original (9 rounds in random
order on one pinned core; data: [data/atomic-rc.tsv](data/atomic-rc.tsv)):

| Variant | Geometric mean vs plain | Range over the 22 programs |
|---|---:|---|
| every update atomic (Swift's approach) | 1.148 | 0.99 to 3.08 (11-spiral); 14-csv-report 1.41, 17-grades 1.41 |
| plain while the count is positive, else an out-of-line atomic update (Lean 4) | 1.006 | 0.96 to 1.07 |

Nothing is shared in these programs, so the Lean variant never takes its atomic path: it measures
what single-threaded code pays for being ready to share, one compare and a well-predicted branch
per update. Its spread around 1.0, from 0.96 to 1.07, is the noise of this measurement, so its cost
is too small to see here. Making every update atomic would make Thorn 15% slower on average and
three times slower on the program that moves the most values, before any thread exists. That
rules it out under objective 2.

## How it fits the runtime

- **Encoding.** As in Lean 4: a positive count belongs to one thread and is updated with plain
  instructions, as today; a negative count is shared and is updated atomically, in a function kept
  out of line; immortal values are never counted. The fast path is one sign test, which strings
  already make and which lists, maps and enum boxes would gain. The measured variant keeps today's
  -1 for immortal values and counts a shared value with n references as -(n+1); Lean 4 uses 0 for
  immortal values. Either encoding has the same fast path.
- **Sending** a value to a task marks it and everything it holds as shared. Marking walks the
  value once and stops at parts already shared, so a value sent again costs nothing more, but the
  first send of a large structure costs time proportional to its size. That is the case to measure
  in Phase 7.
- **Copy-on-write** must treat a shared value as not unique, so a task never changes in place a
  value another thread can read. It may still change a shared value in place when an atomic read
  shows it holds the only reference.
- **Top-level variables.** Lambdas capture by value, so a task gets its own copy of everything it
  captures. A function that reads a top-level variable directly could race with top-level code that
  changes it later. The checker already finds every top-level variable a function reads, through
  everything it calls; it does this to reject `&` arguments that would let a callee see a
  half-changed value (`ref_global_read`). The same analysis can reject a task that reads a variable
  the main code still changes.

## Alternatives

- **Shared memory with locks** (C, C++, Java, Go): data races are possible and found by tools
  after the fact. Rejected by objective 4.
- **Ownership types** (Rust's `Send` and `Sync` with the borrow checker): the same guarantee, paid
  for in annotations and borrow errors. Thorn gets the guarantee from value semantics.
- **Copying messages** (Erlang): safe, but each send copies the message (large binaries excepted).
  Marking walks a value once and copies nothing.
- **Atomic counting everywhere** (Swift's approach): measured above at 15% on average.
- **Reference capabilities** (Pony): precise, but they add six capabilities to the type system,
  each of which a model would have to learn.

## To decide in Phase 7, with measurements

- **Primitives, in the order to build them.** Parallel versions of list builtins (a parallel
  `map`) need nothing beyond marking. Structured tasks follow: a task's result comes back as a value,
  and a scope waits for its tasks. Then channels.
- **Asynchronous I/O for servers.** Lightweight tasks with blocking calls (no `async` keyword, no
  split between sync and async functions, a scheduler in the runtime) or `async`/`await` (familiar to
  models, but every caller changes). Measure tokens with the syntax probe and throughput with the
  server flagship.
- **A panic in a task**: stop the program, as today, or come back to the waiting scope as an error.
