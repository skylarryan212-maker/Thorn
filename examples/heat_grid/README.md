# Heat grid: explicit OpenCL compute, checked CPU fallback

Run a two-dimensional heat diffusion simulation from Thorn. Each *interior* cell
retains half its value and receives one eighth from each of its four neighbors.
Boundary cells stay fixed. Both implementations compute the same pairs of sums,
then the same two scaled terms, rounding in binary32. They don't update a grid
while reading it.

## Run from a clean clone

Build the compiler from the repository root with `cargo build --locked`. Use a
GNU-compatible C toolchain for native Thorn projects. On Windows x64 the tested
configuration is `python -m pip install ziglang==0.17.1` and
`$env:THORN_CC = 'python -m ziglang cc'` in PowerShell. On Linux x64 use
GCC with glibc 2.34+ (dynamic loading without an extra `-ldl`). The example
does not require OpenCL headers or an SDK. GPU mode needs a local vendor OpenCL
runtime with a GPU device and an OpenCL C 1.2 compiler. No drivers are installed
by this example.

```sh
cd examples/heat_grid
../../target/debug/thorn check --library
../../target/debug/thorn test
../../target/debug/thorn run -- auto 512 32 3
../../target/debug/thorn run -- compare 512 32 9
```

On Windows use `../../target/debug/thorn.exe`. Arguments in order:
`MODE SIDE STEPS ROUNDS`, defaults `auto 256 32 5`. Side is 3–2048,
steps 1–256, rounds 1–51. Each round starts from the *same* nonuniform
deterministic field, not the previous result.

| Mode | Behavior |
|---|---|
| `cpu` | Only the checked, single-threaded Thorn CPU path. No GPU probing. |
| `gpu` | Require a physical GPU-class OpenCL device. No silent fallback. |
| `auto` | Try the GPU, or print `fallback` with the cause and compute on the CPU from the original input. This is an availability policy, not a speed heuristic. |
| `compare` | Require both paths. Alternate which runs first and compare **every** output cell in every round. A shape mismatch, a NaN or absolute difference above 1e-6 fails. |

`THORN_NO_GPU=1` forces the unavailable path. The presence of the variable is
what counts; unset it before testing the GPU. Strict modes return a nonzero
exit on failure. If dispatch fails part-way, its partial output is not
published. Session setup, device identity, peak host working set (KiB,
`-1` if unavailable) and requested device payload are separate from
`run INDEX CPU_NS GPU_NS MAX_ABS_ERROR CENTER_SAMPLE`. Zero in a skipped
timing or an uncomputed error field does **not** establish agreement.

## A reusable boundary

- [src/grid.th](src/grid.th): Thorn validates shape and values, generates
  input and owns the checked CPU path. `grid.cpu` and `grid.gpu` both return
  `[f32]!str`. Inputs are row-major, contiguous binary32 samples in [0,1].
  Non-finite inputs are rejected. Scalar `f32` behavior is not relaxed.
- [native/bridge.abi](native/bridge.abi): session and typed dispatch calls.
  `native.open()` reports a device or a recoverable error. One caller,
  one session per process; don't share this bridge between workers. Close
  after the final dispatch. This is a trusted, app-owned C extension, not a
  new language feature that automatically rewrites loops as GPU programs.
- [native/bridge.c](native/bridge.c): explicit OpenCL C kernel and host
  operations. Query at most 16 platforms, choose their first reported GPU,
  create the context on its specific platform, reject endian mismatches,
  and use one in-order queue without relaxed math.
  One blocking upload, one kernel per step, one blocking readback. Order and
  the final read synchronize the reused device buffers with the host. There
  is no host readback between steps. The borrowed input stays immutable.
  Thorn copies the readback before calling the producer's release function.
  Device buffers are released on success and on errors. A failed buffer
  release counts as a dispatch failure; a failed or backwards clock aborts
  the measurement rather than publishing a misleading duration.
- See [Phase 10 evidence](../../docs/decisions/phase-10.md) for the supported
  scope, paired timings, memory accounting, measured crossover and limits.

To run the automated hardware check from the repository root:

```sh
python3 examples/heat_grid/tools/measure.py --thorn target/debug/thorn --gpu
```

On Windows use `python` and append `.exe`. Omit `--gpu` on hosts without an
accelerator; that run verifies the forced fallback and failure behavior, **not**
GPU execution. To change the sweep, pass e.g.
`--widths 96 128 160 192 --steps 32 --rounds 16`.
## Phase 21 batched thermal trays

One synthetic pipeline, several execution paths: smooth independent square
thermal trays, then sum their output in a fixed order. This represents
processing many tiles from independently bounded experiments, not
decomposing a single connected grid across devices. Try it from this
directory:

```sh
thorn test
thorn build
./target/heat_grid batch serial 32 16 32 4 7
./target/heat_grid batch cpu     32 16 32 4 7
./target/heat_grid batch auto    32 16 32 4 7
./target/heat_grid batch compare 32 16 32 4 7
```

Use `target\heat_grid.exe` on Windows. Arguments after the mode are side,
tray count, steps, worker count and repetitions, then an optional deadline
in milliseconds (zero is off). `serial` ignores worker count and does not
accept a nonzero deadline; `cpu` uses the typed pool even at one worker.
`gpu` is strict; `compare` also verifies the serial and chosen worker
results cell by cell. `auto` chooses an available GPU, not a performance
threshold, and recomputes from original input on CPU after GPU failure.
Set `THORN_NO_GPU=1` to exercise that path. Append `0 cells` to see every
sample for small cases (max 4,096 values).

The host owns rows of contiguous `[f32]` samples. The same checked Thorn
tile function runs serially or in [typed workers](../../docs/tasks.md#typed-numeric-batches).
A call copies numeric chunks without serializing; a worker never shares
a Thorn list with its caller or runs GPU code. Pool startup and message
copies matter for small jobs. The fixed-order sum starts at zero and
accumulates after mapping, by tray and then by row-major cell, in binary64.
Each stencil step rounds in binary32 without fast math or contraction.
The tile size is 3–256, up to 512 trays and 8,388,608 samples total. The
fixed edge cells are never evolved.

The reusable OpenCL bridge keeps one owner-thread session for a known
shape. Open and identify the device, reserve two device buffers and
one private host readback buffer, then repeat:

1. Pack into the caller's reusable upload list, then synchronously copy
   to device slot zero. Validate the exact shape and the `[0,1]` range.
2. Run the explicit tray kernel in-order, switching device slots every
   step, then wait for the queue. Between dispatches and after the fence
   it checks the requested deadline, which applies to dispatch, not
   context creation or transfers. It cannot preempt an in-flight driver
   call. CPU cancellation is also cooperative, at stencil-step boundaries.
3. Read the completed slot back synchronously. The bridge must validate
   the result before Thorn copies it into a new list. A later read or
   close cannot change that result. Close attempts to release both device
   allocations and the session even when one release reports a failure.

No data are shared across Thorn workers or held by the GPU without an
explicit upload. A bad stage/shape is rejected without advancing the stage.
A driver failure invalidates the session; there is no partial output.
If internal disposal reports a release failure, the next explicit close
reports it once before a session can be opened again. The CLI reports the
operation and cleanup errors together instead of falling back after failed
cleanup. The kernel is a
registered implementation in the trusted example bridge, not a general
runtime GPU-program executor. The original single-grid commands still work.

`tools/batch_compare.py` builds portable library-only CPU peers and uses
an independent binary32 oracle. For the physical device pass use
`--gpu`; without it the script only verifies CPU and forced fallback.
`--receipt FILE` requests a bounded timing sweep on a quiet machine.
The Windows NVIDIA path measures host processes (including runtime and
driver), device payload and warm/cold stages separately. See the [design
and evidence](../../docs/decisions/phase-21.md) for measurement limits.
