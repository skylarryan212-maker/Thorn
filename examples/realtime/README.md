# Real-time numerical kernels

Two working numerical kernels, an ordinary v1 command-line host and a reference
runner. No audio hardware is required. The only C bridge functions are a
monotonic clock and a wait; neither is called by a marked function.

From a checkout, with Rust, Python 3.10+ and GCC (or set `THORN_CC=clang`):

```sh
cargo build --locked
python3 examples/realtime/tools/verify.py --thorn target/debug/thorn
```

To run directly, with `thorn` on PATH:

```sh
cd examples/realtime
thorn check --library
thorn test
thorn run -- sim 1000 paced
thorn run -- audio 1000 paced
thorn run -- audio 16 fast 1 dump
```

- `sim`: 256 moving masses, two fixed end points, a displaced midpoint. Update
  velocity then position every 2 ms. No adaptive time step or skipped work.
- `audio`: 48 kHz mono, 128 samples per block. A DC blocker, one-pole low-pass
  and soft limiter preserve filter state over block boundaries. The input is
  a repeatable two-tone signal with a DC offset. The output goes to a memory
  sink, **not** an audio driver. Timing includes the filter call and guard,
  not the waveform generator, device latency or the OS wake-up delay.
- `pcm`: same audio path with your own mono samples on stdin as whitespace-
  separated numbers, exactly 128 per block. Use `pcm N fast 0 dump` to
  process N blocks offline. Only this mode reads all input before starting.
- Arguments after mode: block count (1–100000), `paced` (absolute host
  schedule) or `fast` (no wait), optional extra processing budget in ns
  (0 = off), optional `dump`. A missed deadline or exceeded budget counts
  once. Never retry; keep the state advance but mute late audio blocks.
- First line: `ns blocks p50 p95 p99 max misses schedule_misses`, nearest-rank
  percentiles of the marked calls, including time to read the second clock.
  The second line gives the final center position and velocity or last
  sample and low-pass state. Dump appends every position/velocity pair
  (final simulation frame) or every output sample (all audio frames).
  Input loading, optional capture, timing storage and reporting allocate
  outside the kernels. This is soft real-time processing, not a promise of
  hard deadlines or a particular sound card's behavior.

[Contract, measurement scope and evidence](../../docs/decisions/phase-9.md).
