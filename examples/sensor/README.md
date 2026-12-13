# A Thorn sensor filter without an OS

This is a complete program for the **Thorn sensor lab board**, a tiny,
single-hart, little-endian RV64IM emulator target. A host supplies at most
128 signed readings and one starting estimate. [filter.th](filter.th)
clamps 12-bit data, limits the effect of a spike, then moves the estimate by
a quarter of the remaining error using floor division. Every state goes back
into the output mailbox. There is no OS, allocator, libc, file I/O, interrupt
controller or floating-point unit in this contract.

## Reproduce from the repository root

Use a virtual environment with Python 3.12+ and a host Rust toolchain. On
x86-64 Linux, the checked setup uses Rust 1.92.0, Zig 0.14.1, Unicorn 2.1.4
and pyelftools 0.32. These optional dependencies are for the emulator proof
only; the ordinary compiler does not install them.

```sh
python3 -m venv ../thorn-sensor-venv
. ../thorn-sensor-venv/bin/activate
python -m pip install ziglang==0.14.1 unicorn==2.1.4 pyelftools==0.32
cargo build --locked
target/debug/thorn emit-c --target rv64im examples/sensor/filter.th
python examples/sensor/tools/verify.py --thorn target/debug/thorn --out ../sensor-run
```

To use an existing Zig binary pass `--zig /path/to/zig` and skip the Zig
package. The new `--out` directory retains `step.c`, `sensor.elf`, and the
individual arithmetic probe images. Omit it for a temporary directory.
[verify.py](tools/verify.py) cross-compiles with Zig's Clang driver
(`riscv64-freestanding-none`, `generic_rv64+m`, LP64, no default libraries,
`-Os`), checks the ELF layout, then executes **the linked RV64IM machine
instructions** in Unicorn. There is no native host fallback.

## Compiler and board boundary

`thorn emit-c --target rv64im FILE.th [-o OUT]` selects the checked v1
subset. A single source file must contain exactly one
`no_alloc step(sample:int,state:int):int` (names of the two value parameters
are arbitrary). The compiler accepts scalar int/bool locals, assignment,
conditionals and returns, checked signed 64-bit addition, subtraction,
multiplication and negation, comparisons, boolean logic, floor division and
modulo. No loops, function calls, types, imports, top-level code, floating
point, heap values or unchecked access. The checker also limits a step to
512 visited typed IR nodes and 32 locals including parameters. These are
complexity limits, **not** a promise of stack size or deadlines for a
different program.

The compiler supplies `int64_t thorn_step(int64_t sample, int64_t state)`.
Arithmetic faults call the board's non-returning `thorn_fault(int line)`
before a partial result can be committed. Only the trusted board adapter
touches raw addresses. [start.S](start.S) initializes the aligned stack,
calls [board.c](board.c) and halts in a loop. [layout.ld](layout.ld)
rejects writable globals, an overflowing RX image or a moved halt marker.

| Region | Size | Contract |
|---|---:|---|
| 0x00010000 | 8 KiB | Code and constant data, read/execute, entry at start |
| 0x20000000 | 4 KiB | Read/write mailbox; 2,088 bytes defined below |
| 0x20001000 | 4 KiB | Unmapped guard |
| 0x20002000 | 4 KiB | Read/write stack, grows down from 0x20003000 |
| Heap | 0 | No dynamic memory API or heap region |

Mailbox fields are consecutive little-endian 64-bit words: unsigned count,
status, completed count, fault line, signed starting estimate, 128 signed
inputs, 128 signed outputs. Host writes only before entry and reads only at
halt (0x10010). Status 1 means complete. Status 2 rejects a count over 128
before accessing inputs. Status 3 reports arithmetic failure with a source
line and leaves only previously completed outputs. This isn't an ABI for
an arbitrary chip or an interrupt-safe driver.

The verifier checks the complete output against an independent integer model,
untouched output bytes, allowed mailbox reads and writes, stack writes,
16-byte stack alignment, a 100,000-instruction cap and the observed stack
high-water mark. A 16-byte stack budget deliberately fails in the monitor.
This is a **host assertion**,
not automatic on-device recovery. The instruction cap is not a cycle count.
See [target measurements and limitations](../../docs/decisions/phase-12.md).
