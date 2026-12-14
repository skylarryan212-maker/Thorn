# Phase 22: Icicle emulator candidate, physical gate open

The staged path connects a real RV64 Thorn build to board-style I/O and to
the Phase 16 catalogue without altering the default compiler, runtime or
language. It deliberately reuses the Phase 12 filter and Phase 16 import
format. The firmware runs independently of the desktop. The input is a
deterministic replay of timing-gate intervals over an emulated UART, not a
claim that a connected sensor was sampled.

[Run the candidate](../../examples/icicle/README.md) and find the remaining
qualification steps in [#128](https://github.com/skylarryan212-maker/Thorn/issues/128).

## Implementation and boundaries

| Portion | Candidate |
| --- | --- |
| Target | Microchip PolarFire SoC Icicle, MPFS250T; RV64IM + Zicsr, little-endian LP64, M-mode, one active U54 |
| Build | Ordinary Thorn `emit-c --target rv64im` for the numeric filter; Zig 0.14.1 for linking; no host ABI, libc or allocator in the firmware |
| Startup | Hart selection, per-boot zeroing and stack paint, direct trap status, bounded two-segment ELF with no initialized writable data |
| Board boundary | MMUART1 polling and CLINT timer; one small handwritten C adapter; no interrupt scheduling, external flash writes, real sensor wiring or automatic device discovery |
| Data boundary | One bounded batch to a checked capture file; exact interval and CRC-32 validation; new JSONL into the unchanged catalogue; invalid input never becomes a committed record |

The model map and MMUART layout come from [QEMU's board implementation](https://github.com/qemu/qemu/blob/v10.0.3/hw/riscv/microchip_pfsoc.c)
and [MMUART model](https://github.com/qemu/qemu/blob/v10.0.3/hw/char/mchp_pfsoc_mmuart.c).
The actual kit has its own [board documentation](https://www.microchip.com/en-us/development-tool/mpfs-icicle-kit).
We use the emulator's 1 MHz CLINT rate for the documented model. The QEMU
serial backend doesn't qualify a physical divisor, clock rate, cabling,
overrun threshold, throughput or energy use. The timer diagnostics are
virtual ticks, not measured board latency. The host importer is not part
of the freestanding image.

## Reproduced evidence

* **Build and layout.** Four fresh Windows output directories, Rust 1.92.0
  for the Thorn CLI and Zig 0.14.1 for RV64, made identical generated C,
  stripped ELF and monitor layout. Keeping local assembler symbols had
  produced different ELF metadata while loaded bytes were unchanged;
  the final boot image is stripped of all symbols. The monitor uses a
  separate digest-bound map and rejected an older map for another ELF.
  Boot ELF SHA-256:
  `162862ef4031f1f8942f32c82ea9a5fc036e78637591af98550283f4f7f213e3`.
  File size 8,792 bytes including ELF tables/alignment, **2,928** loaded
  RX bytes, **16** zero-initialized static RAM bytes and **4,096** reserved
  stack bytes. This describes the image and link map, not physical flash
  consumption or the board's RAM layout under HSS.
* **Instruction fixture.** Windows x64, Python 3.13.14, Unicorn 2.1.4;
  16 cases and 139 exact accepted rows. Covers all 128 slots, discarded
  malformed and partial sessions, both receive timers, counter wrap,
  modeled RX errors and TX stalls, warm startup with dirty BSS/stack and
  parking the non-owner hart. Unicorn starts the owner just after the
  `mhartid` read because its single hart ID is fixed. The guest stack
  pointer went 304 bytes deep on successful runs and 320 on error paths.
  The deepest writes were 296 and 320 bytes, respectively, excluding the
  initial full-stack paint. Replaying this exact Windows-built ELF on
  Debian produced an identical instruction receipt.
* **SoC-model replay.** Debian 13 x86-64, QEMU 10.0.13, same Windows-built
  ELF. Six separate cold boots: 136 exact accepted interval rows, idle
  before first input, wrong count, out-of-range sample, sample timeout and
  interruption followed by a fresh boot. It started at `_start` and
  exercised the real model's two harts, CLINT and MMUART. Maximum guest
  stack paint observed was 296 bytes. Guest paint is a lower bound on stack
  writes up to the footer, not the same as the maximum pointer depth or
  a hardware measurement.
* **Source-to-database.** Windows Phase 16 catalogue built with Zig 0.17.1
  as the native C compiler. It committed, queried and re-exported all 128
  rows from the QEMU capacity capture. A separate Unicorn capture of the
  same input made a byte-identical export. Best 11,769 ms, sum 1,538,088 ms;
  SQLite integrity and ordered rows checked by Python as a second reader.
  Eight negative converter cases reject before creating output. A duplicate
  import and an incomplete batch with 128 valid new rows both failed and
  left the original database unchanged.
* **Control.** `cargo fmt --all -- --check`, Clippy with `-D warnings`, and
  all 194 workspace tests passed on Windows with Rust 1.92.0. Only the new
  example, receipts and documentation are changed; no existing test
  selection or standalone bootstrap requirement is relaxed.

Raw [layout](../../examples/icicle/evidence/layout.json),
[instruction cases](../../examples/icicle/evidence/instruction.json),
[board-model cases](../../examples/icicle/evidence/qemu.json),
[catalogue checks](../../examples/icicle/evidence/catalogue-qemu.json) and
the [board-model UART fixture](../../examples/icicle/evidence/qemu-capacity.uart)
are included. QEMU tick fields can differ between replays. Compare exact
ordered `(sequence, raw_ms, filtered_ms)` tuples instead.

## Physical acceptance still required

There is no confirmed connected Icicle Kit, physical sensor, qualified
serial path or assigned independent operator. This is a separate gate
from code review, not a request to flash an unidentified device.

1. Record the exact board revision, MPFS device, firmware/HSS/FPGA image
   and clock, verified UART route/levels/settings, timing source, and an
   approved, recoverable boot medium. First validate the board-specific
   handoff; the QEMU direct-load ELF isn't a flash image.
2. Have an independent operator reproduce the build on a clean computer,
   confirm the approved physical loader and recovery, boot and inspect the
   exact image, and read a real timing source. Then capture the same
   recorded 1-, 8- and 128-interval stimuli from the replay and compare
   raw and filtered rows and catalogue exports. Keep acquisition latency
   separate from the filter work.
3. Measure cold and warm reset/recovery, idle, missing samples and
   controlled overrun with a disposable fixture. Document the actual
   payload placement and flash/RAM limits; measure stack high-water and
   minimum SP on the physical kit where possible. Use separate clocked
   evidence before making any physical latency or bounded-I/O claim.

Until those results exist, no physical target, deployment recipe, hard
real-time bound, general HAL, OS or second ISA is supported by this change.
