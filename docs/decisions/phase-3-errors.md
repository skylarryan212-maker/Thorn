# Phase 3: errors

**Decision.** A function that can fail returns a result `T!E`, `Ok(v)` or `Err(e)`, where `e` is
any type. Postfix `x?` passes an error up; `x??y` replaces it with a fallback, which may also be
`continue`, `break` or `return x`. Results must be used. Bugs still panic (exit code 101). Bad data
(a malformed number, a missing key or index, a failed `read` or `write`) panics too, unless `?` or
`??` follows the expression: then the failure is an `Err(str)`, which `?` passes up and `??`
replaces. Spec v1, Errors section;
prototype behind `--v1` (commit `ef13f3d`).

## What it replaces

v0 could only panic, so a program that had to survive bad input checked it first
(`w.isdigit?int(w):0`) or returned sentinels (`-1`), which nothing forces the caller to check.
Every domain on the roadmap needs recoverable errors: servers, file tools, parsers. The objective
asks for errors caught before the program runs, so failure must be visible in types and at call
sites.

## Alternatives, measured

Mean tokens over the seven pinned tokenizers, from [the syntax probe](../research/syntax-probe.md)
(sections "Phase 3"):

| Task | Thorn v1 | Others |
|---|---:|---|
| pass a parse failure up | `x?` 19.14 | prefix `try` 19.14, Python's implicit exceptions 20.71, Rust 50.43, Go 85.86 |
| use 0 when a number does not parse | `??` 7.29 | `?:` 7.29, Zig `catch` 8.29, method `.or()` 8.43, Rust `unwrap_or` 11.43, Python try/except 17.57 |
| skip lines that do not parse | `??continue` 16.43 | Zig `catch continue` 16.43, Python 26.29, Rust let-else 28.14 |
| replace a failure with a message naming the input | `??return Err(..)` 13.43 | Rust `map_err` 23.29, anyhow `context` 22.29, Python `raise from` 27.29 |
| inspect a failure | `match` `Ok`/`Err` 21.0 | Python try/except 22.14, Rust `match` 30.14 |
| write the type | `int!str` 8.71 | Zig order `str!int` 8.71, `Result[int,str]` 10.14, Rust 15.86 |
| fail with a message | `return Err(..)` 11.57 | a `fail`, `raise` or `throw` keyword or an `err()` call 11.14 |

- **Unchecked exceptions** (Python, C++, Java's unchecked kind) cost about the same tokens to
  propagate, but failure is invisible: nothing at a call site or in a signature says that a call can
  fail, so nothing checks that a failure is handled. Rejected. Swift's `throws` and `try` make them
  visible, which is the design chosen here with other spellings.
- **Multiple returns** (Go) cost 4.5 times the tokens of `?`. Rejected.
- **Rust's `Result` and `?`**: v1 takes the mechanism with shorter spellings, and leaves out
  `Option`, `map_err` and the `From` conversions. `T!()` with `Err(())` marks a missing value, `??`
  gives defaults, and `??return Err(..)` changes the error, so they cost no extra spec tokens.
- **Zig's error unions** are the closest design, but Zig's errors are names without data; v1's
  can be any value, usually a message. Zig writes `E!T`; v1 writes `T!E`, which costs the same
  tokens and reads like Rust's `Result<T,E>`, which models have seen far more often. Zig's `catch`
  became `??`, one token cheaper.
- **A `fail`, `raise` or `throw` keyword** would save 0.4 tokens per early failure, but `Err` is
  needed anyway to build and match results, and as a function's last expression it needs no
  `return`. A keyword would be a second spelling of the same thing.
- **Separate safe APIs** (`get` beside `[]`, `try_int` beside `int`) would add a name per
  operation. v1 reuses the expression: `xs[i]` panics as before, `xs[i]?` and `xs[i]??0` recover.
  A bad `int(s,base)` base stays a panic, because that is a bug in the program, not bad data.

Two details came from writing the spec. A plain value returned from a fallible function means
`Ok`, so the happy path is written as in v0. `x?` is the error pass-up only when the next token
cannot start an expression; otherwise `?` begins `c?a:b`, as in v0, so no v0 program changes
meaning. `f(x)?-1` therefore starts a conditional, and without its `:` it is a compile error whose
help says to write `(f(x)?)-1` (`tests/v1/fail/ternary_needs_colon`).

## Prototype and tests

Results are C structs held by value: a tag and a union of the two payloads. `?` leaves through the
function's ordinary return path, which releases every live reference. Golden tests
`tests/v1/run/errors`, `error_paths` (every early exit, checked by the debug allocator for leaks)
and `quiet_fallbacks` (every recoverable failure under `??` and under `match`). Fail tests cover an
ignored result, `?` on a plain value, mismatched error types, a non-exhaustive match and a fallible
lambda used as a sort key; panic tests cover the bugs that stay panics and `?` at top level (exit
code 1).

## Costs

- **Spec:** +335 tokens (pinned mean), the largest of the v1 features: the type row, the `??` and
  `x?` operators and the Errors section.
- **Run time** ([phase3-runtime.md](../../bench/report/phase3-runtime.md)): passing a failure up two
  calls costs 0.97 times the v0 sentinel code; with 1- and 4-byte payloads, 0.62 times; `int(w)??0`
  takes 0.76 times as long as `w.isdigit?int(w):0`. The first measurement found two hidden costs.
  Results took 4 times (`results`) and 5.5 times (`small_results`) as long as the sentinel code,
  because a one-byte tag followed by padding made the CPU stall on every result. And `int(w)??0`
  took 1.65 times as long as the v0 check, because `??` built error messages that it then dropped.
  Both were fixed before the numbers above were taken (commit `338e520`;
  [phase3-compare-fixes.json](../../bench/report/phase3-compare-fixes.json)).

## Evidence from the pilot

None of the 8 failed attempts in [the pilot](../../bench/report/phase3-pilot.md)'s 56 trials came
from a v1 feature. On 07-expressions, a parser whose errors pass through every level, v1 programs were 19.5%
(Haiku) and 14.3% (Sonnet) shorter than v0 programs. `??` appeared in 4 of the 14 v1 answers, and
`?` in both 07 answers. One sample per cell; these are signs, not proof.

## Not decided here

- Shorter ways to add context to an error, and stack traces. `??return Err("bad port {s}")` covers
  the common case, a message that names the input; keeping the original message as well takes a
  `match` today.
- Typed errors across modules: an enum works today; conventions belong to the standard library
  (Phase 5).
- Isolating a panic, for example one request in a server (Phase 7). Panics stop the program.
