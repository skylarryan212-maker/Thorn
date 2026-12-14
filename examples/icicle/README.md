# Icicle interval recorder (emulator candidate)

Boot an RV64 firmware image, feed it recorded timing-gate intervals over
the emulated UART, and import the filtered readings into the existing
[offline catalogue](../catalogue). The filter runs as native target
instructions compiled from [Thorn](../sensor/filter.th), not on the host.
The small [adapter](board.c) owns startup, the timer, UART and framing.

**Not ready to flash.** The named target is the Microchip PolarFire SoC
Icicle Kit (MPFS250T). The candidate has been exercised on its QEMU
machine model and a smaller instrumented instruction fixture, not on a
physical kit. This example does not depend on or test real sensor wiring,
HSS, the physical UART clock or a board's flash partition. See the
[evidence and open hardware gate](../../docs/decisions/phase-22.md).

## Replay without a device

Start from a clean checkout with the ordinary Rust-built Thorn CLI, a
native C compiler for the catalogue, and Python 3.11 or newer with SQLite.
Use the target tools in a private environment, not a system install:

~~~sh
python -m pip install ziglang==0.14.1 unicorn==2.1.4 pyelftools==0.32
cargo build --locked -p thorn
python examples/icicle/tools/image.py --thorn target/debug/thorn --out icicle-image
python examples/icicle/tools/replay.py --elf icicle-image/icicle.elf --out icicle-instruction
python examples/icicle/tools/catalogue.py --thorn target/debug/thorn \
  --capture icicle-instruction/capacity.uart --out icicle-catalogue
~~~

On Windows, pass `target/debug/thorn.exe`. Choose new output directory
names for each run. The firmware builder uses Zig 0.14.1 via Python, or
`--zig /path/to/zig`; this is separate from your native C compiler choice.
It leaves `step.c`, the stripped boot file `icicle.elf`, and `layout.json`.
Keep that layout next to the ELF for the instruction monitor: it contains
the required symbol addresses and must match the ELF's SHA-256. The
intermediate `icicle-debug.elf` has debug information and may contain
local build paths; it is not the reproducible boot artifact.

To test the actual [Icicle machine model](https://www.qemu.org/docs/master/system/riscv/microchip-icicle-kit.html)
on Linux, supply `qemu-system-riscv64` from a trusted package. The tested
version is [Debian QEMU 10.0.13](https://packages.debian.org/trixie/qemu-system-riscv).

~~~sh
python examples/icicle/tools/qemu_replay.py --qemu "$(command -v qemu-system-riscv64)" \
  --elf icicle-image/icicle.elf --out icicle-qemu
python examples/icicle/tools/catalogue.py --thorn target/debug/thorn \
  --capture icicle-qemu/capacity.uart --out icicle-qemu-catalogue
~~~

Use `--data` if that packaging needs a separate QEMU data directory.
The replayer starts a fresh two-hart VM per case with no display, disk,
network peer or monitor. QEMU needs its configured 1,537 MiB guest address
space; that is not measured host RSS or the firmware's RAM requirement.
Its [generic ELF loader](https://www.qemu.org/docs/master/system/generic-loader.html)
loads the image into L2-LIM and sets the reset PCs. It does **not** boot HSS.
Use the instruction fixture for deterministic counter wrap, fault-mode
UART and retained-RAM startup. Use QEMU for the CPU/SoC mapping and actual
emulated UART. Neither is a substitute for the physical replay.

To convert a saved LF-terminated capture separately:

~~~sh
python examples/icicle/tools/import_capture.py \
  examples/icicle/evidence/qemu-capacity.uart icicle-laps.jsonl
~~~

Use `catalogue migrate` on a new database, then import the JSONL as in
the [catalogue guide](../catalogue/README.md). Keep this as a disposable
test lane. The source intervals are synthetic 10,000–14,095 ms readings,
not results from an actual race. Raw intervals remain in the UART capture;
the JSONL contains the filtered intervals in the existing millisecond field.

## Narrow board and file interfaces

* The M-mode entry reads `mhartid`; only hart 1 can set up the stack,
  install the trap handler or touch the UART. The other hart parks. Code has
  a 16 KiB linker window, BSS 4 KiB and stack 4 KiB; only the instruction
  fixture makes the intervening guard page inaccessible. This isn't an
  MPU setting on the kit. There is no heap, firmware OS or network.
* The adapter uses the model's MMUART1 byte registers (4-byte stride) and
  a coherent high/low/high CLINT timer read. It waits idly by polling
  before the first byte. Once begun, reads and writes are bounded. Model
  limits use 2,000,000 ticks for a frame and 30,000,000 ticks for
  accepting the sample sequence, plus polling limits. They do not establish
  physical timing or a low-power idle mode.
* Inbound ASCII is `B <count>\n`, then up to 128 `S <interval_ms>\n` lines.
  Wait for `THORN22 1\n` before `B`, wait for its echoed `B <count>\n`,
  and wait for the preceding `D` before sending the next sample.
  Accepted output is `D <sequence> <raw_ms> <filtered_ms>\n`, then
  `E <count> <crc32> <paint_bytes> <elapsed_ticks>\n`. The lowercase CRC-32
  covers only the complete `D` lines including their LFs. It detects
  corruption; it is not authentication. A TX failure may break a line.
* In the filter, subtract 10,000 from the raw sample, start the state at
  2,048, clamp each delta to ±128 and add its floor division by four.
  Return to milliseconds by adding 10,000. `import_capture.py` checks the
  full trace, including values against a separate integer reference, before
  creating a **new** JSONL file. An error, a truncated trace or a second
  session mixed into the file is not a successful capture. The guest runs
  one session per boot; it does not silently reuse a partial one.
