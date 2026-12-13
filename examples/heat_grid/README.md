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
