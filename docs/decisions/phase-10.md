# Phase 10: one explicit GPU workload with a checked CPU path

The [heat-grid project](../../examples/heat_grid) makes an explicit choice
between a Thorn numerical loop and an app-owned OpenCL C kernel. It is **not**
automatic offload or a general-purpose Thorn-to-GPU compiler. The general
language addition is a small [typed buffer extension](../projects.md#native-c-bridge)
to the native project ABI, useful for other numerical adapters too.

## Contract and alternatives

A read-only, contiguous `[f32]` view has an element count, not a byte count.
Calls borrow it synchronously. A `[f32]!str` result is copied before producer
cleanup, including on errors. Returned buffers can never be adopted as
reference-counted Thorn lists: the producer need not use the Thorn allocator,
and no output aliases an input after return. This costs one extra host copy;
a zero-copy lifetime system would be a new contract. A trusted C plugin can
still provide invalid storage. There is no claim that external routines are
allocation-free or permitted inside a `no_alloc` call.

The OpenCL host bridge uses [the OpenCL 1.2 API](https://registry.khronos.org/OpenCL/specs/1.2/html/OpenCL_API.html)
through a platform runtime, without requiring matching GPU hardware or an SDK
to build a CPU-only application. OpenCL was selected over a vendor-specific
runtime for this narrow proof, not as the last word on portable GPU support.
A missing loader or accelerator, failed program build or failed dispatch is a
recoverable error. `auto` reports the failure and recomputes on CPU from the
unchanged input. Neither `gpu` nor `compare` will count such a run as success.

Both paths consume a deterministic, nonuniform `N × N` grid in [0,1].
On every step the four-neighbor stencil uses the same binary32 operation
order and identical fixed boundaries. No relaxed-math, no reduction and no
in-place updates. `compare` rejects a shape mismatch, NaNs or maximum absolute
error above 1e-6; cell values, not checksums, are compared. 1e-6 is a bounded
absolute tolerance for this normalized experiment, not a general guarantee
of bitwise floating-point equivalence.

## Clean-checkout measurements

Tested the program and compiler at `2719272` on Windows 11 x64, i9-14900KF,
RTX 4070, rustc 1.92.0, Zig 0.17.1 as the native C compiler, native release
profile for the application. **Background-load diagnostic**, not an idle
benchmark: NVIDIA reported 46% GPU use before the sweep, 15% after; the CPU
sample before was 3%. The workload is brief, not a sustained throughput test.

```powershell
cargo build --locked
$env:THORN_CC = 'python -m ziglang cc'
python examples/heat_grid/tools/measure.py --thorn target/debug/thorn.exe --gpu
```

Timings are wall time, not GPU event timestamps. **Setup** loads the runtime,
finds the GPU, creates a context and queue, and builds the OpenCL kernel.
The first call is separate to expose deferred work. Warm medians use eight
paired trials, alternating which side runs first. The CPU path includes
validation, two host buffers, edge initialization and every simulation step.
The GPU path includes validation, buffer creation, a blocking upload, 32
ordered dispatches, a blocking readback, the result copy into Thorn and
device-buffer cleanup. Both exclude shared deterministic input generation,
post-run output comparison and printing. Each grid size starts a new process;
neither the vendor's driver cache nor ambient OS scheduling is controlled.

```text
OpenCL NVIDIA GeForce RTX 4070 driver 610.88; 32 steps; 8 warm pairs
side setup_ms first_cpu_us first_gpu_us cpu_us gpu_us cpu/gpu GPU_wins max_abs_error device_bytes peak_host_KiB
16 89.463 15.90 792.80 15.80 482.30 0.033 0/8 0 2048 119524
32 98.462 75.60 775.40 75.85 470.60 0.161 0/8 0 8192 119440
64 88.899 306.00 1125.30 302.05 467.05 0.647 0/8 0 32768 119412
96 98.788 694.90 1443.10 676.00 450.95 1.499 8/8 0 73728 119520
128 98.099 1225.50 979.10 1212.80 702.15 1.727 8/8 0 131072 119392
192 91.272 2915.00 974.50 2781.25 786.00 3.538 8/8 0 294912 120232
256 98.249 5076.80 1581.20 5010.25 959.95 5.219 8/8 0 524288 121000
512 96.801 20585.50 1967.00 20501.75 1488.95 13.769 8/8 0 2097152 124504
1024 97.210 82505.00 3778.10 82362.10 3516.20 23.424 8/8 0 8388608 139868
```

The first sweep switched from CPU to GPU wins between 64 and 96 per
side **after** setup. A separate replay of 64, 96, 128 and 192 (same
command with `--widths 64 96 128 192`, or one `compare N 32 9` per
size) had 0, 4, 8 and 8 GPU wins out of eight warm pairs respectively,
again with zero error. At 96 the GPU varied from 474.3 to 1,130.5 µs,
versus 691.4 to 813.0 µs on CPU. Treat 64–128 as a transition band
for this workload, not a stable threshold or an idle-device result. Replay
on a quiet target before selecting a backend for a different application.

At 1024 the warm medians were 82.36 ms on a single CPU thread and 3.52 ms
on the device path, but a single GPU run with setup was **slower**:
97.21 + 3.78 ms versus 82.51 ms on CPU. Keep the context open when drawing
conclusions about repeated work.

### Memory scope

`CL_MEM_SIZE` queries confirm both device buffers. For N per side, their
total payload is `8 × N²` bytes. **Not** total VRAM: driver context, program,
queue, temporary storage and internal allocations are excluded. Each upload
and download transfers `4 × N²` bytes once per timed call, not per step.
Thorn retains the source grid. CPU computation uses two additional host grids;
GPU readback transiently holds one host grid plus its new Thorn copy. Compare
mode can retain the peer result. Host peak is the measured whole process
peak working set, not just those listed payloads or the memory of a single
path. It includes the OpenCL runtime. Timing and memory are not extrapolated
to other GPUs.

## Negative controls and limits

The portable suite covers odd/even steps, a 3×3 and 5×5 impulse with known
answers, input immutability, shape and range rejection, idempotent teardown,
empty and malformed foreign results, bad UTF-8 and release accounting.
The standalone runner forces the no-device path and requires strict modes to
fail. Hardware mode also runs an odd 17×17 grid for three steps, checking
both readback parity and the two queried buffers.

A clean Linux x86-64 checkout at the same commit passed all 149 workspace
tests, formatting and Clippy, plus both focused project tests with debug
allocation checks and again with address, undefined-behavior and float-cast
sanitizers. Without an OpenCL platform the Linux `auto 17 3 2` command also
identified a real enumeration failure (-1001) and used CPU, reporting zero
device bytes. The Windows 17×17 test reported 2,312 device bytes and zero
error. The full Windows and macOS suites are separate CI checks.

Physical acceleration was not tested with another vendor, on macOS or Linux,
on a discrete device under sustained load, or in WebAssembly. The CPU
fallback is single-threaded, not a comparison with optimized multicore or
other languages. The `auto` mode selects *availability*, not a threshold
derived from one device.

## Independent review

A separate GPT-6.3 Astra (Max) review of [#81](https://github.com/skylarryan212-maker/Thorn/pull/81)
started at `23c5904`. The [test driver](../../compiler/tests/fixtures/heat_grid_opencl.h)
exercises the actual host and CLI without needing hardware. It reproduced
two problems:

- With a CPU-only first platform and a GPU on the second, a context using
  the implementation-defined [default platform](https://registry.khronos.org/OpenCL/specs/unified/html/OpenCL_API.html)
  could fail with `-32`. The host now specifies the platform that returned
  the device.
- A simulated buffer-release failure still produced a successful GPU row.
  Both releases are now attempted, the first failure is propagated and no
  failed readback is returned. A second-step dispatch failure also checks
  the queue drain. In both cases `auto` recomputes on CPU while `gpu` and
  `compare` fail. Corrupting a corner instead of the printed center sample
  fails the full-grid comparison.

The bridge also rejects returned lists too large for a pointer difference
before allocating. The [ABI test](../../compiler/tests/projects.rs) covers
nested temporary views, caller mutation, malformed lengths, and release of
a non-null cleanup pointer on error. The CLI now rejects an unavailable or
backwards clock rather than subtracting a failed reading.

On Linux x86-64, Rust 1.92 and GCC 14.2, formatting, Clippy and
`cargo test --locked --workspace -j2` passed (150 tests, one optional
browser test ignored). Repeated `cargo test --locked --test projects -- native_f32_buffers heat_grid`
with the debug allocator and separately with AddressSanitizer, undefined
behavior and float-cast-overflow checks. The three cases passed in both
configurations. The real missing-platform run returned `-1001` and took
the expected fallback; both strict modes failed as required.

A separate scratch check compared all 21,592 CPU cells for
`(side, steps)` = (3,1), (3,2), (4,1), (5,7), (7,256), (17,3),
(29,12), (65,32) and (127,8) against Python. Round the two neighbor-pair
sums, their sum and each output to binary32 with `struct.pack/unpack`;
convert the printed values back to binary32. All cells matched, and the
input still matched its original seed. A scripted failed start time
produced a clock error. These checks are not device timings. The physical
GPU numbers above are for the original measured revision, not a claim of
a post-review speedup.
