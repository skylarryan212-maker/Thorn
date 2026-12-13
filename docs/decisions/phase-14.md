# Phase 14: callable native libraries

**Candidate under [#87](https://github.com/skylarryan212-maker/Thorn/issues/87).**
The implementation checks and [independent review](#independent-review)
are separate. This is not a public release, a Phase 13 human trial or a
claim about all foreign code.

## Decision

Use the existing v1 module graph, `!str` errors and bridge checker. An explicit
`native = "library-v1"` root adds exactly the public functions defined in
`src/lib.th` to the typed compilation graph. Do not export implementation
helpers, guess types for callers, acquire process streams, or add syntax.
The public [status and ownership contract](../projects.md#native-library-v1)
is generated from the same typed roots the backend emits. The common forms
are UTF-8 packet → owned UTF-8 result or signed 64-bit result, both fallible.

The generated static library holds its runtime privately. A handle owns one
validated input snapshot. The caller must serialize library access. The first
live handle starts character and literal storage; destroying the last drops
it. The export wrapper passes an extra reference when a Thorn parameter is
consumed, copies a returned success or error into independently owned bytes
and drops the Thorn value. An integer success needs no result allocation.
The library uses the plain allocator instead of retaining the CLI's pool.

Native adapters remain separate C units, checked against the same declarations
as their caller. Private bridge entry names are prefixed per package. A final
link probe requires real definitions for the reachable calls without running
the adapter at build time. This avoids distributing a resolver or dynamic
loader and leaves native dependencies out of source archives. A source-only
library still works as before. A public C++ ABI, arbitrary callbacks, mutable
shared data and portable dynamic linking are outside this step.

## Proof through real callers

In [the telemetry example](../../examples/telemetry), a C converter gets JSON
while an independent C++ display updates a running record from successive
packets. Both link from just the header and archive. The Thorn code calls a C
packet decoder, validates decoded times and supplies both outputs. A cut-off
packet fails in C; an out-of-range valid integer fails in Thorn. Neither
consumer reimplements the decoder or the summary.

Local Linux x86-64, Rust 1.92.0, GCC/G++ 14.2, Zig 0.17.1. Base
`e365c4411b2dc0f242501583be3109755b20699a` rejected the example as an
unsupported native interface. Candidate checks:

- `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`
  and `THORN_CC=gcc cargo test --locked --workspace` passed, 164 tests with
  one optional test explicitly replayed and passing with Zig and Node 24:
  `cargo test --locked --test projects browser::run_the_generated_browser_command -- --ignored --exact`.
  The 38 benchmark programs in v0 and v1 produced byte-for-byte identical
  `thorn emit-c [--v1] FILE` versus the base. This is not a performance claim.
- All five tests in [the independent host suite](../../compiler/tests/native_library.rs)
  passed under each of the following settings. They use fresh directories
  (including spaces), recompile the two clients separately, compare six
  generated packet sizes against independently computed results, test bad
  inputs and adapter results, check signature and link failures, and exercise
  simultaneous handles, nested release paths, repeated calls, empty outputs,
  UTF-8, embedded NUL and a second, pure library with a mutated input.

```sh
THORN_CC=gcc cargo test --locked --test native_library
THORN_CC='python3 -m ziglang cc' cargo test --locked --test native_library -- --test-threads=1
THORN_CC='gcc -DTHORN_DEBUG_ALLOC' cargo test --locked --test native_library
THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie' \
    ASAN_OPTIONS=detect_leaks=0 cargo test --locked --test native_library
```

- The [512-cycle fixture](../../compiler/tests/fixtures/library_lifecycle.c)
  passed with ASan and UBSan. LeakSanitizer could not run under the test
  host's process tracing. As a separate check, GNU ld counted 144,647
  successful allocations and 144,647 releases directly referenced by the
  normal linked fixture, adapter and archive in this run. The count can vary
  by compiler. Balance is not proof about all allocations or arbitrary inputs.
  To repeat on Linux, with this compiler on PATH:

```sh
(cd examples/telemetry && THORN_CC=gcc thorn build)
out=examples/telemetry/target
gcc -std=c11 -Dmain=run_cycles -I"$out" -c compiler/tests/fixtures/library_lifecycle.c -o "$out/cycles.o"
gcc -std=c11 -Wl,--wrap=malloc,--wrap=calloc,--wrap=realloc,--wrap=free \
    compiler/tests/fixtures/library_balance.c "$out/cycles.o" "$out/telemetry_v1.a" -lm -o "$out/balance"
"$out/balance"
```

- A disposable [preview](../../preview/README.md) from the committed compiler
  sources was installed by verified digest and pinned as `0.1.0-preview.14`
  in a clean copy of the telemetry project. The pinned `version`, `doctor`,
  `check`, `build`, `test` and `fmt --check` commands passed. Both consumers
  compiled with `-Wall -Wextra -Werror -pedantic-errors` and produced the
  documented output: 3 laps, 70,000 ms best, 71,441 ms mean and three record
  updates. This identifier was local, not a published binary or signing claim.

## Support boundary

The [native CI matrix](../../.github/workflows/ci.yml) runs the host suite in
`cargo test` on Ubuntu x86-64/GCC, macOS arm64/Apple Clang and Windows x64/Zig.
Linux Zig is a second **Linux** run, not a Windows run. Verify actual native jobs
on the final PR revision before merge; this implementation pass did not run
macOS or Windows locally. No cross-target archive, self-hosted compiler
support, freestanding build, hard real-time guarantee or validation of
malicious C. Resource exhaustion and checked runtime faults can terminate
the host; only declared errors and boundary statuses are recoverable.

## Independent review

A separate OpenAI reviewer checked [PR #89](https://github.com/skylarryan212-maker/Thorn/pull/89)
from `e003ef5` against `e365c44`. Three integration issues were corrected:

1. The first [Windows job](https://github.com/skylarryan212-maker/Thorn/actions/runs/49159898107/job/151226093509)
   failed during the final link probe. Zig could open the verbatim Windows
   source path but could not resolve its quoted `thorn.h` include. Pass the
   same checked, conventional include directory as for the object builds.
2. A host with a French numeric locale got `1.,5|1,50` instead of
   `1.5|1.50`. The library now checks formatting and parsing and temporarily
   selects dot decimals on the calling thread when needed. It restores the
   thread setting before publishing either success or failure. The regression
   fixture covers the fast and fallback parsers, formatting, error returns
   and restoration. The comma-decimal check runs where installed.
3. A valid UTF-8 input could yield malformed diagnostic bytes when a number
   preview clipped a multibyte character at byte 60. Validate outbound text,
   report malformed results or diagnostics as explicit owned errors, and
   test that the returned bytes are valid input to the API. **Separate
   follow-up:** fix the common parser's byte cut in `thorn_rt.h`; this change
   protects the C boundary and does not change ordinary CLI diagnostics.

On the corrected Linux x86-64 code, format and Clippy checks passed and
the workspace passed 165 tests (one optional browser test excluded from
that count). All six library tests passed separately with GCC 14.2, Zig
0.17.1, the GCC debug allocator and GCC ASan/UBSan without leak detection,
including the French locale. A repeat of the direct GNU ld check counted
144,647 allocations and as many releases. The 38 programs in each of the
two language modes still produced identical C to the pre-PR compiler.

The review also linked a second, independently written library beside
telemetry, kept two live handles, checked the 16 MiB input boundary and
tested text and integer results. Both example clients built with strict
warnings. An independent integer reference matched 259 JSON reports and
the running records of a 259-packet stream, with all packet sizes from
1 to 256, both lap bounds and nine rejection controls. Use the final head's
native matrix for Windows and macOS evidence, not the Linux runs. The
review is limited to the documented serialized, trusted-caller profile.
