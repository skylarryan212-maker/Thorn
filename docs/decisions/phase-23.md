# Phase 23: bounded local collection, cancellation and replay

[Run the example](../../examples/collector/README.md) or follow the
[coordination issue](https://github.com/skylarryan212-maker/Thorn/issues/130).
One desktop batch reserves a fixed sample vector, reads bounded records,
checks a cooperative deadline, and transactionally writes a complete
batch. The optional trace reproduces ordinary failures and normal
decision order without replaying the OS. The public compiler, runtime and
existing examples stay unchanged.

## What the policy guarantees

| Contract | Enforced behavior | Outside this claim |
| --- | --- | --- |
| Owned sample bytes | One preallocated `[int]` vector, 8 bytes per retained interval, 0 to 524,288 payload bytes, no-allocation checked write | Entire process memory, SQLite and disk quotas |
| Framing | Small C adapter checks a regular-file handle and copies at most one bounded record; ASCII commands with strict decimal and LF; an exact counted footer with EOF | Pipes, live sockets, devices, mutable input or data authenticity |
| Scheduling | One owner, explicit cancellation record, inclusive monotonic deadline at complete input checkpoints, deterministic logical clock for replay | Hard real-time bounds, preempting file I/O or SQLite commit, arbitrary scheduler replay |
| Persistence | One transaction with the batch ID and every interval; rejected batches don't publish; fresh invocation reads durable status; an already committed ID is not replaced | External copies, database edited by other software, crash timing beyond the documented SQLite transaction behavior |
| Diagnostics | Versioned JSONL, normalized policy decisions and a terminal result; replayable inputs preserve chronological decisions | Recovering unrecorded bytes, arbitrary system errors, or independent physical timing |

This is a desktop-only continuation: the Phase 16 ledger primitives
support the durable write, and Phase 9's checked no-allocation contract
guards the core staged write. Phase 22's actual board/sensor/operator gate
remains [#128](https://github.com/skylarryan212-maker/Thorn/issues/128).
Nothing here establishes a firmware budget, and it does not stand in for
the Phase 17 outside deployment trial.

## Verification

The fixed corpus keeps reduced examples of the exact-boundary deadline
and byte-limit cases, cancellation after a staged row, clean newline
truncation, overlong input and trailing content. The independent oracle
uses Python's own parser and an append-only shadow collection; it does not
implement the Thorn buffer or database publication path.

Windows x64, Rust 1.92 source-equivalent compiler and Zig 0.17.1:
91 policy sequences (17 fixed, 72 seed-23 and two extra boundary cases),
353 exact events, seven failed trace round-trips and one live-clock
round-trip. Ordinary SQLite failure on the second write undid both the
first row and batch marker. A fresh process then committed the same batch
once, and a retry with a different payload left it unchanged. A directory
was refused before staging any records. Four invalid policies were
rejected; direct SQLite reads also verified the final ledger.

The original Windows command line is checked for ASCII before entering
the collector. The verifier requires the normal ASCII input/output flow
and refuses non-ASCII input, database or executable arguments before
opening any file. The POSIX verification instead requires the supplied
UTF-8 filenames to work. Neither restriction nor fact is a change to the
compiler or to other examples.

The new test runs through the normal `verify` jobs, after existing
workspace tests, using the pinned Python version and each job's usual
native C compiler. There is no language, compiler, runtime, benchmark or
existing test selection change.

## What tracing costs

Ten counterbalanced Windows 11 x64 pairs on a Core i9-14900KF
(24 cores / 32 logical processors), with Zig 0.17.1. Each process
captured and committed the same 32,768 intervals into its own
already initialized database. The sample payload was 262,144 bytes.
Every stored row was checked. The measurement includes process startup,
input handling and the durable write, with stdout redirected to locally
saved files in both modes.

| Mode | Median process CPU | Median peak working set | Output per run |
| --- | ---: | ---: | ---: |
| Quiet | 31.25 ms | 6.24 MiB | 99–100 bytes |
| Trace | 93.75 ms | 6.24 MiB | 2.83–2.84 MB |

Median paired process CPU ratio: **3.0×**. The CPU counter is coarse; quiet
runs ranged from 15.625 to 46.875 ms and traced runs from 93.75 to 109.375
ms. This supports leaving per-record tracing opt-in. It does not mean
the collector or compiler generally takes three times as long. Neither
quiet-host attempt met the predeclared idle threshold for every pair.
No elapsed-time comparison is asserted. Working set is a whole-process
observation, not the payload limit.

In a separate live-clock run, a 1 ms acquisition budget stopped at the
observed 16 ms Windows clock checkpoint, with 39,240 readings staged and
none committed. This verifies that the real clock is used and an expired
batch stays unpublished. It does not establish a 1 ms scheduling or
response guarantee.

Raw [functional](../../examples/collector/evidence/windows-functional.json)
and [Windows CPU/working-set](../../examples/collector/evidence/windows-trace-cpu.json)
receipts are included. The Windows measurement uses Microsoft's
[process times](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes)
and [working-set counter](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters).

~~~sh
python examples/collector/tools/measure.py --thorn target/debug/thorn \
  --out collector-measurement --rows 32768 --pairs 10 --cpu-only
~~~

Without `--cpu-only` the tool requires a quiet host before every pair.
The benchmark writes only synthetic records and fresh local database files.
