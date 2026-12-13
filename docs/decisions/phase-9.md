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
each nonempty buffer must have one owner, otherwise the call exits 101
before mutation. This prevents implicit copy-on-write, even on a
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

## Review

Implementation evidence only. An independent review of the effect boundary,
copy-on-write precondition, generated C and evidence is required before merge.
