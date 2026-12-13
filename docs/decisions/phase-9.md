# Phase 9: predictable numerical kernels

**Scope:** v1 native numerical code, including projects. Reuse contiguous
typed lists for owned buffers and the C compiler's ordinary scalar math and
vectorization. No new storage layout, allocator API, manual SIMD, changed
floating-point rules or deadline guarantee. The reference target is Linux
x86-64/GCC. The host example also has Windows and macOS clock paths. CI
checks the project and contracts on the native matrix; it does not reproduce
timings there. No browser or device-driver claim.

## Contract

```th
no_alloc gain(&samples:[f32],level:f32)=
 for i in range(samples.len):samples[i]*=level
```

`no_alloc` is a contextual v1 modifier, not a reserved identifier. After
monomorphization the compiler walks each marked specialization and its
directly called Thorn functions, including untaken paths. A marked call
admits numbers, booleans and flat preallocated `&` lists of either. It
returns a scalar or nothing. List operations inside are limited to length,
indexing and element updates. Helper arguments must be scalars or references
to scalar locals. Allocate and initialize outside the call. The compiler
rejects list rebinding and forwarding, managed locals, resizing, globals,
matching, non-range iteration, closures, native or dynamic calls, worker
control, I/O, string handling and recovery paths. Unsupported operations
fail closed even if a particular optimization could elide the allocation.
Ordinary application checking verifies reachable specializations;
`thorn check --library` covers typed exports too. Test generics at their
actual argument types.

The boundary starts **after argument evaluation**. Before entering the body,
each allocated buffer must have one owner, even if its length is zero. An
empty list with no backing storage needs no check. A shared buffer exits
101 before mutation. This prevents implicit copy-on-write, even on a
read-only path. Prefer fresh buffers or preallocate independent copies.
Keep bounds, arithmetic and conversion checks; runtime errors still exit
101. Existing unmarked functions called on their own are unchanged.

Marked programs use the whole runtime, not a separately cached runtime
object. A per-thread guard wraps the body so early returns and nested
marked calls restore the caller's prior state. A future accidental request
through a Thorn allocator stops before allocation; a reused free-list block
counts too. The regression suite injects an allocation at each of five API
entry points after code generation to exercise the guard. Define
`THORN_ALLOC_AUDIT` in `THORN_CC` for an owner-thread summary on normal exit.
Request counts are not bytes or OS calls. The contract is about Thorn heap
allocation in the marked body. It excludes argument preparation, process
startup, OS and C math library internals, stack use, error reporting and
other threads. It proves neither termination nor a bound on stack depth.
Unverified external code may not be called from marked bodies.

## Evidence

Reproduce with the [example instructions](../../examples/realtime). Clean
Linux x86-64 checkout of the implementation, Rust 1.92, GCC 14.2, `-O2`,
`-ffp-contract=off`; one paced run on a shared AMD EPYC 9V74 VM. Absolute
times, not a speed comparison. Timing uses two monotonic clock readings.
Linux memory is the maximum sampled process VmHWM (50 ms polls); it includes
the host, runtime, timing data and both kernels' buffers but may miss
post-processing immediately before exit.

| Workload | Calls | p50 / p95 / p99 / max (ns) | Observed peak KiB | Hot requests | Outside requests | Late |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| 500 Hz simulation | 1000 | 1002 / 1812 / 30204 / 153232 | 788 | 0 | 308 | 1 |
| 48 kHz audio | 1000 | 481 / 892 / 1302 / 131266 | 816 | 0 | 308 | 0 |

The Linux scheduler can miss an absolute deadline despite a short kernel
call. Only state samples are counted as numerical payload: 4,128 bytes for
two 258-entry f64 buffers and 536 bytes for 128 f32 samples and three f64
states. The extra 1 ns processing-budget control had 16 misses in 16 calls
for each kernel. The output was all zeros for audio; simulation advanced
exactly 16 steps. Neither path retried work.

The Python reference computes out-of-place edge forces; Thorn computes a
discrete Laplacian. Check every position and velocity after 1, 137 and 2000
steps. Maximum absolute error 8.11e-15 or less, tolerance 1e-10 for
rounding over coupled steps. For 7,680 PCM samples, use independently
rearranged filter arithmetic and explicitly round f32 input and output.
Maximum absolute error 2.98e-8, tolerance 2e-7 for f32 and shortest decimal
output. Project shape tests also verify continuity over split blocks.
The same references and budget checks passed with both `THORN_DEBUG_ALLOC`
and GCC AddressSanitizer + undefined behavior + float-cast-overflow checks:

```sh
THORN_CC='gcc -DTHORN_DEBUG_ALLOC' python3 examples/realtime/tools/verify.py --thorn target/debug/thorn --verify-only
ASAN_OPTIONS=detect_leaks=0 THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -no-pie' python3 examples/realtime/tools/verify.py --thorn target/debug/thorn --verify-only
```

## Independent review

A separate GPT-6.3 Astra (Max) review started from `cf205b8`. Valid
programs hit two incorrect exit-101 paths before the corrections:

- A scalar index helper in `xs[0]=xs[next(&i)]` temporarily retained the
  buffer until after the write, causing an unnecessary copy.
- A temporary owner from a scalar argument such as `add(&xs,xs[:].len)`
  was still live at the uniqueness check. A slice used in the index of a
  different reference argument could do the same.

Marked programs now save the scalar result and release any temporary
owners created to evaluate it, before the following write or call.
Snapshots needed by other operands remain live: genuine aliases still fail.

[Golden coverage](../../tests/v1/run/no_alloc.th) exercises both fixes and
early exits during argument setup. The [integration test](../../compiler/tests/no_alloc.rs)
now also runs both paced hosts for two calls on each native CI platform,
checking output shape and miss accounting, not latency thresholds.

Rechecked the corrected code on Linux x86-64, Rust 1.92.0, GCC 14.2:

- Formatting, Clippy with warnings denied, 147 workspace tests (one
  optional browser test ignored), plus the reference and overload checks
  under normal, debug-allocator and sanitizer builds above. The 38
  unmarked benchmark sources emitted byte-identical C in v0 and v1 versus
  `cf205b8` (76 comparisons). This is not a speed comparison.
- In a scratch copy, 42 existing v1 output fixtures kept their exact
  results with a marked scalar function and call appended under the debug
  allocator. Three additional live-alias controls correctly failed at entry.
- A separate displacement-only simulation reference after 4,096 ticks
  agreed within 5.83e-14 across 516 values. An extra 8,192 PCM samples
  (silence, impulse, alternating input and seeded noise) agreed within
  2.94e-8. With a scripted clock in a scratch host, a scheduler miss
  coinciding with a budget miss counted once; subsequent audio retained
  filter state and the simulation never retried a step.
- One shared-VM run of 1,000 paced calls per kernel reported zero hot
  requests, 308 outside requests each. Simulation: p50/p95/p99/max
  1002/1572/2103/65077 ns, 784 KiB sampled peak. Audio:
  421/1171/27832/105627 ns, 816 KiB. This run had no schedule misses;
  an earlier revision recorded four for simulation and one for audio.
  These are host observations, not device timings or a deadline guarantee.
