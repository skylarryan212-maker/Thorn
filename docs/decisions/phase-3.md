# Phase 3: semantics v1

Phase 3 had to decide the memory model, types, errors, modules and concurrency that the whole
roadmap rests on, without losing v0's density or safety. Each topic has its own record with the
alternatives, the prototype and the measurements:

| Topic | Decision | Spec tokens | Run time vs the v0 code it replaces | Record |
|---|---|---:|---|---|
| Errors | `T!E` results, `x?` passes an error up, `x??y` falls back (also `??continue`, `??break`, `??return`); bugs still panic | +335 | 0.62 to 0.97 | [errors](phase-3-errors.md) |
| Memory | values never alias; `&` parameters change the caller's variable in place; read-only parameters are borrowed | +82 | 1.04, and v0's `xs=f(xs)` is no longer quadratic | [memory](phase-3-memory.md) |
| Types | `i8`…`u64`, `f32`; checked overflow with `+% -% *% <<%`; function types `A->R`; interfaces deferred | +225, +145 | 0.51 (wrapping), 1.00 (function values) | [types](phase-3-types.md) |
| Modules | a file is a module: `use a.b as c`, `geo.name`, `_` private, no cycles | +122 | none (one merged program) | [modules](phase-3-modules.md) |
| Concurrency | race freedom from value semantics; Lean 4-style shared reference counts; not prototyped | 0 | +0.6% (within noise) for the count check, against +14.8% for always-atomic counts | [concurrency](phase-3-concurrency.md) |

## What exists

- **Spec v1** in [spec/thorn.md](../../spec/thorn.md): 3,766 tokens (pinned mean), up from 2,835
  (+931, +32.8%); 5,151 Claude-native tokens, up from 3,932. Every v1 example in it runs in the golden test
  `tests/v1/run/spec_examples.th`.
- **Prototypes behind `--v1`** in the compiler, with golden tests in `tests/v1/` (9 run, 52 fail,
  9 panic). Every v0 golden test and benchmark solution also runs under `--v1` and must give the
  same result.
- **A migration path**: [docs/migration-v1.md](../migration-v1.md). All 22 benchmark solutions and
  every golden and example program behave the same under `--v1`. The four things v1 rejects that v0
  accepted are listed there with their fixes. v1 is not the default yet; making it so is a change
  to the driver and the spec's first paragraph, left for after the review.

## Evidence

- **Tokens.** The [syntax probe](../research/syntax-probe.md) measured every syntax choice against
  its alternatives with the seven pinned tokenizers. Each record cites its rows.
- **Run time.** [phase3-runtime.md](../../bench/report/phase3-runtime.md): the 22 benchmark programs
  run at main's speed in v0 and v1 mode (geometric means 1.000 and 1.003), and no v1 feature is
  slower than the v0 code it replaces. Measuring the features found two hidden costs in results, a
  CPU stall on their tag and error messages built for `??` to drop. Both were removed.
- **Learnability.** [phase3-pilot.md](../../bench/report/phase3-pilot.md): Claude Haiku 5.5 and
  Sonnet 5.5 wrote programs for seven tasks with each spec, from the spec alone. Sonnet passed all
  of them on the first try; Haiku passed 6 of 7 on the first try with each spec. No failure came
  from a v1 feature: in the main run, every failure was a Python spelling (`and`/`or`,
  `a if c else b`), and parse errors now name the Thorn spelling of each. v1 programs were about 5%
  shorter, and 14–20% shorter on the error-heavy parser. The pilot also measured Claude's tokenizer
  for the first time: Thorn uses 41.8% fewer tokens than Python and 62.0% fewer than Rust.

## The main open risk: the spec

The v1 spec costs 1,330 more native tokens per task to read than v0. On the pilot's short tasks,
v1's shorter programs and shorter reasoning did not win that back. Tokens per correct program rose
about 19% for both models, the same pattern Phase 2 found for v0 against other languages. The spec
is a fixed cost per session, so it pays off only on longer work, which the
[long-session study](https://github.com/skylarryan212-maker/Thorn/issues/12) is meant to measure.
Each feature's spec tokens are listed above so they can be weighed against its use. Two ways to cut
the cost are worth measuring next. One is a core spec with sections a model reads only when a task
needs them, since most tasks use one or two v1 features. The other is the cheaper ways to learn that
Phase 6 lists.

## Deferred, and to which phase

| Question | Where it is decided |
|---|---|
| Removing the remaining reference counting of locals and loop variables (Perceus, borrow inference) | Phase 4 |
| Separate compilation, and whether exported functions must then declare types | Phase 4 architecture review |
| Interfaces for generic code | Phase 4 review or Phase 5 standard library |
| Unsafe code, raw pointers, C interop | Phase 5 |
| Packages and a manifest | Phase 5 |
| Reference types for shared mutable structures with identity | when a flagship program needs them |
| Threads, tasks, channels, asynchronous I/O | Phase 7, concurrent servers |
| Arenas, allocators, a no-allocation mode | Phase 7, real-time and embedded |
| Saturating arithmetic | when a program needs it |

## Review

Pending: the memory model and type system get the independent review that AGENTS.md requires
before spec v1 is merged.
