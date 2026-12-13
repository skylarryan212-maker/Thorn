# Phase 12: a bounded freestanding scalar target

**Decision:** add an explicit `emit-c --target rv64im` path. It compiles a
useful state transition for one bare-metal emulator board without bringing
up the hosted runtime. It does not make ordinary Thorn applications run
unchanged on microcontrollers.

Use the ordinary optimizing compiler. The optional Linux bootstrap CLI
does not implement this target flag. We checked that both compilers can
still type-check the filter as regular v1 source. The hosted backend
emitted identical C on all 38 benchmark sources in both modes before and
after this change (76 comparisons, no timing claims).

## Tradeoffs

A normal native build assumes files, an allocator, a process and libc.
Stubbing those symbols would let unsupported programs compile and then
fail on a board. An entirely different expression compiler would be easy
to drift from the language's checked math. Instead, parse and check a v1
entry, inspect the **typed** program, accept only a bounded scalar subset,
and invoke the same function generator with a small target prelude. No
unchecked arithmetic, new pointer operations, assembly expressions or
foreign callbacks are exposed to Thorn. A handwritten board adapter only
provides reset, input/output and fail-stop handling. The trusted boundary,
toolchain pins, linker assertions, byte layout and commands are in
[the sensor example](../../examples/sensor).

This is intentionally a code-generation target, not a package installer,
flasher or simulator inside the compiler. The normal CLI and platform CI
don't require a cross toolchain or emulator. The separate verifier checks
both successful computations and failure paths on the target instruction
set.

## Reproduction and results

On Linux x86-64 using Rust 1.92.0, Zig 0.14.1, Python 3.12, Unicorn 2.1.4,
and pyelftools 0.32, run the commands in the example:

- The linked sensor ELF occupied **5,088 bytes** on disk. Its single
  loadable read/execute segment was **372 bytes** (8,192 bytes available),
  SHA-256 `a11465bce5567b076be957d94243c2c39fcb7ad6ccaf9f0e44d52c425d87dad9`.
  No writable globals, heap region or allocator. The mailbox is 2,088
  bytes in a 4 KiB page; the stack has its own 4 KiB page.
- Across 31 runs, 1,030 completed output samples matched an independent
  Python model exactly. Peak **observed** stack use was **80 bytes**, including
  startup and adapter, from the minimum aligned stack pointer or written
  address. Longest path in this suite: 5,609 instructions. Other programs,
  optimization levels and boards need independent measurements.
- The full 128-sample capacity succeeded. Declared counts 129 and
  2⁶⁴ − 1 returned status 2, zero completed and an untouched output
  region. Arithmetic overflow returned status 3, recorded line 4 and
  kept the first result when the second sample failed. The emulator also
  caught the deliberately short 16-byte stack budget. This does not mean
  hardware will catch an arbitrary stack overrun.
- Twenty-four additional generated images passed 1,176 checks against exact
  integer arithmetic, including both signs, signed limits, zero divisors,
  short-circuiting, compound assignments, early returns and required
  faults. The oversize program and unsupported syntax gates run in the
  portable CLI tests, without the emulator.

These measurements describe an emulated single-core lab board, not hardware
timing. A different board needs its own memory map, reset/boot behavior,
peripherals and validation. Nested calls, loops, interrupts, additional ISAs,
an OS, inline assembly and heap support remain outside this milestone.

## Independent review

A separate review found that an all-return final conditional was rejected
as a non-scalar expression. The default compiler already had this issue
at `09adb7fa`; the experimental stage 2 accepted it. For example:

```thorn
no_alloc step(a:int,b:int):int=
 if a>0:return b
 else:return -b
```

A trailing conditional whose arms all exit now stays a control-flow
statement. No arm is skipped by the effect or target checks. The portable
tests cover explicit and mixed returns and still reject a list, I/O or a
loop in a branch. Two extra target images exercise both forms, including a
checked negation fault. Five independent hosted branch examples gave the
same answers as stage 2. Against the parent, hosted `emit-c` output,
diagnostics and exit codes matched for every tracked Thorn source in both
modes (557 files, 1,114 comparisons). This is corpus evidence, not proof of
equivalence on arbitrary programs.

A separate emulator harness compared the whole 4 KiB mailbox and traced
its reads and writes across 425 sensor runs, including signed limits,
excess counts and a fault on the second sample. All 12,229 completed values
matched an integer model. The largest of those paths used 5,662 instructions
and the observed stack peak remained 80 bytes. In temporary linker controls,
a 256-byte flash region rejected the image by 116 bytes; a live writable
global triggered the linker's assertion. Neither experiment altered the
board contract or tested physical hardware.
