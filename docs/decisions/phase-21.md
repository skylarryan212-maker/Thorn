# Phase 21: reusable worker and device buffers

Thorn projects can dispatch typed `[f32]` chunks to checked Thorn workers
and collect results in input order. The [thermal trays example](../../examples/heat_grid#phase-21-batched-thermal-trays)
runs the same pipeline on serial CPU, a bounded CPU worker pool or an
explicit OpenCL device. CPU-only builds do not need OpenCL headers, an
installed driver or a GPU.

## Design

- `tasks.map_f32` uses the existing bounded pool and effects checks. It
  copies each chunk into a worker-owned list and copies raw f32 bytes
  back; it never publishes worker heap storage or serializes floats to
  text. Errors are UTF-8. No partial results are published on error,
  cooperative cancellation or deadline. It does not automatically
  partition work, retain a worker pool or mutate shared buffers. Queue
  size bounds waiting jobs, not total results.
- Process independently bounded thermal trays in row-major order. Each
  pass reads the old tile and stencils only its interior into the other
  buffer. Operation grouping is `center*0.5 + ((left+right)+(above+below))*0.125`
  with distinct binary32 operations and fixed edges. The caller reduces
  from zero using binary64 addition in the same tray-major/cell-major
  order. CPU `grid.tick` is checked and allocation-free with unique
  buffers. The worker callback still allocates working storage and checks
  cancellation between steps.
- The owner opens one explicit OpenCL session for one known shape,
  reserving two reusable device buffers and separate host upload/readback
  buffers. Transfers are synchronous. Dispatch checks the deadline
  between steps and after the final fence, but cannot interrupt a driver
  call. Driver failure invalidates the session. `auto` reports failure and
  recomputes on CPU with the original input; strict modes do not fall back.
  The kernel is registered in the trusted example bridge, not loaded at
  runtime from arbitrary source. Neither the native ABI nor the release
  backend changes.

## Verification

Portable tests exercise typed ordering, caller immutability, stable
reduction, copy and result lifetime, reuse, rejected lengths/ranges,
invalid callbacks, early worker errors, cancellation and deadlines.
The software OpenCL fixture checks the real host's state transitions,
double open and repeated read refusal, odd/even buffer selection,
changing input with reused buffers, and cleanup after reserve, upload,
dispatch, synchronization, readback or release failures. It also simulates
a slow fence and invalid device output. This fixture is not a physical
accelerator test.

Independent review found that internal disposal dropped release errors,
so a second close could let the CLI report successful fallback. The
corrected bridge keeps a pending cleanup failure until explicit close,
blocks reopening before the failure is observed, and reports both
failures together. Combined partial setup, reserve and dispatch failures
with failed release are checked in auto and strict modes.

The independent Python binary32 reference checks full outputs at 3, 5, 17,
19 and 23 per side, with odd/even passes, multiple trays and three seeds.
Windows ran **167,244 cell comparisons** across Thorn serial, 1/2/4 workers,
forced fallback and physical OpenCL, and four CPU configurations in each
of Rust and C++. CPU comparisons required equality; GPU acceptance was
absolute error at most `1e-6`. At seven timed shapes the separate
full-output replay also compared **1,872,456 cells** per lane for CPU
workers and GPU against serial Thorn. Every tested physical result
matched exactly.

## Same-machine evidence

[Raw results](data/phase21/windows-rtx4070.json): Windows 11 x64,
Core i9-14900KF, GeForce RTX 4070 (driver 610.88), Rust 1.92.0,
Zig 0.17.1 (Clang 22.1.8) for C and C++. The clean measured revision
was `93e94ed491789899282f752b1a3c60f0c5edda4f` (tree `9ecd567c`).
Two randomized blocks per shape, eight runs per process (first and
seven repeated), thirteen paths, 182 processes and 1,456 runs. A block
entered below 12% sampled utilization: CPU 2.64–11.99% and GPU at
most 7% beforehand, CPU up to 17.59% and GPU up to 9% afterwards.
Those samples cannot rule out activity between them. No per-core
affinity or driver-cache purge. Full-cell comparisons ran separately;
every timed reduction was compared with the Rust serial reference.

CPU time includes buffer handling, kernel, reduction and worker startup
where applicable. Rust and C++ controls use the same stencil, sample
validation, fixed edges and output order. They use static partitions and
reuse one scratch tile per worker instead of paying for Thorn's queue,
cancellation and copy semantics. This is a strong CPU comparison for
the workload, not equivalent runtime features. No GPU Rust/C++ control
is claimed. All use native optimized builds without fast math.
Shared input generation, printing and oracle checks are not timed.

Warm wall time in milliseconds (32 steps, lower is better):

| Trays (side × count) | Thorn serial | Thorn 1 | Thorn 2 | Thorn 4 | Thorn GPU | Best Rust / C++ CPU | GPU faster than Thorn 4 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 3 × 4 | 0.0013 | 0.0910 | 0.2100 | 0.2127 | 0.2849 | 0.0008 / 0.0007 | 5/14 |
| 8 × 4 | 0.0126 | 0.2126 | 0.1182 | 0.2099 | 0.3386 | 0.0030 / 0.0030 | 4/14 |
| 16 × 8 | 0.1237 | 0.2663 | 0.2252 | 0.2227 | 0.2968 | 0.0209 / 0.0175 | 5/14 |
| 32 × 16 | 1.2132 | 1.3311 | 0.7562 | 0.4845 | 0.2432 | 0.1133 / 0.0925 | 13/14 |
| 64 × 24 | 7.6806 | 7.8669 | 4.1236 | 2.3601 | 0.4798 | 0.3237 / 0.4003 | 14/14 |
| 96 × 32 | 22.9774 | 23.3053 | 12.2088 | 6.5950 | 1.2609 | 0.8298 / 0.8485 | 14/14 |
| 128 × 32 | 41.7557 | 41.9830 | 21.7405 | 12.1731 | 2.0143 | 1.2436 / 1.2327 | 14/14 |

The warm GPU crossover against four Thorn workers was between **2,048 and
16,384 samples** in this size sweep. At the largest size, four workers
were **3.45×** the speed of one; GPU was **6.04×** the speed of four.
The best Rust and C++ CPU median each beat the Thorn GPU median at every
sampled size. This doesn't determine overall language speed.

GPU timings include packing, validation, upload, dispatch, fence,
readback, the result copy and reduction. Setup includes context and
kernel creation and buffer reservation; the vendor can still reuse its
driver cache across processes. At the largest size, setup was 103.43 ms
and the first GPU call was 2.75 ms, versus 12.14 ms for the first four-worker
call. No setup-inclusive first GPU call beat Thorn's four-worker CPU
path in this sweep. `auto` selects by availability, not by this crossover.

| Trays | GPU setup + first (ms) | Peak host KiB: Thorn 4 / GPU | Peak host KiB: Rust 4 / C++ 4 | Reserved device bytes |
|---|---:|---:|---:|---:|
| 3 × 4 | 109.41 | 5,660 / 122,056 | 4,712 / 5,176 | 288 |
| 8 × 4 | 112.76 | 5,684 / 122,132 | 4,736 / 5,180 | 2,048 |
| 16 × 8 | 96.65 | 5,740 / 122,084 | 4,812 / 5,228 | 16,384 |
| 32 × 16 | 100.96 | 6,084 / 122,092 | 5,024 / 5,700 | 131,072 |
| 64 × 24 | 101.39 | 7,004 / 124,016 | 5,972 / 6,184 | 786,432 |
| 96 × 32 | 101.90 | 8,892 / 128,884 | 7,180 / 7,568 | 2,359,296 |
| 128 × 32 | 106.18 | 11,672 / 133,316 | 9,128 / 9,492 | 4,194,304 |

Peak host working sets are the maximum across both blocks, including
runtime, threads and, on GPU, the device driver. The device columns are
queried buffer sizes, not total VRAM. They exclude the context, program,
and any driver allocations. Each call transfers one four-byte float per
cell in and one back out. Reusing buffers does not remove those transfers.

```powershell
cargo +1.92.0 build --locked
$env:THORN_CC='python -m ziglang cc'
python examples/heat_grid/tools/batch_compare.py --thorn target/debug/thorn.exe --build ../phase21-peers --cxx 'python -m ziglang c++' --gpu
# Add --receipt ../windows-rtx4070.json for paired timing.
```

Only this physical NVIDIA family is qualified. For a second family,
run the full oracle with `--gpu` and repeat fallback checks. For performance
claims, repeat cold/warm and transfer evidence with that device's utilization
instrumentation. A CPU fallback or a software OpenCL fixture is not a
second physical accelerator. Track qualification in [#126](https://github.com/skylarryan212-maker/Thorn/issues/126).
