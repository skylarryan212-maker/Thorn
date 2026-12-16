# Build Thorn with Thorn

This is an **experimental second compiler**. It is not installed by `cargo build`.
Use the ordinary Rust compiler for everyday development, portable builds and
speed. The bootstrap compiler is for working on the compiler itself. It has
a checked, non-optimizing C backend and runs on x86-64 Linux with GCC.

## Try a clean bootstrap

Use a full checkout (including [the pinned seed](seed)), Python 3.12+,
Rust/Cargo 1.92.0, GCC, GNU binutils and a normal Linux filesystem with
`/proc`. Start in the repository root. The output directory must be **new**;
its parent must exist. Running with no `--verify` doesn't need the benchmark
fixtures, Node or Zig.

```sh
work="$(mktemp -d)"
python3 bootstrap/build.py --out "$work/bootstrap"
compiler="$work/bootstrap/stage2/thorn"
"$compiler" check --v1 bootstrap/engine.th
printf 'square(x:int)=x*x\nprint(square(7))\n' > "$work/test.th"
"$compiler" run --v1 "$work/test.th"   # 49
```

Keep the **entire** `stage2/` directory together. It includes the bundled
standard library, checked-value helpers, and runtime sources. There is no
requirement to keep the seed or earlier compilers on the runtime path.
The CLI invokes GCC for native builds. Generated C includes support headers;
use the CLI, not a bare `gcc output.c`, to build projects.

To exercise the complete gate, put Node and Zig 0.17.1 on PATH as well:

```sh
python3 bench/prepare_large.py
python3 -u bootstrap/build.py --out "$work/verification" --verify --web
python3 -u bootstrap/measure.py "$work/verification"
```

Omit `--web` to skip the explicit browser execution check. Omit `--out`
when verifying if you don't want to retain the files. The verification
build compiles test harnesses; it does **not** use them in the stage binaries.
`measure.py` is separate because timings are local observations, not CI
thresholds. For an offline source snapshot without Git metadata, pass
`--archive /path/to/seed.tar.gz` to `build.py` with the
[pinned GitHub archive](https://codeload.github.com/skylarryan212-maker/Thorn/tar.gz/44db0cad69d8bd93c3675da7c653ea6d1d56bbd2).
The archive is checked against its SHA-256; it is not downloaded automatically.

## Where to make a change

| Concern | Source |
| --- | --- |
| Syntax and source positions | [scanner](scanner.th), [grammar](grammar.th), [diagnostic rendering](diagnostics.th) |
| Modules, typed graph, inference and effects | [engine](engine.th), [procedures](procedures.th), [numbers](numbers.th), [values](values.th) |
| Lowering, project planning, package rules, formatter and editor decisions | [engine](engine.th) |
| Generated program values, ownership and checked operations | [values.h](values.h), [ordinary runtime](../compiler/runtime/thorn_rt.h) |
| Command execution, files, tool invocation and editor transports | [standalone_host.c](standalone_host.c) |
| Reproducibility and comparisons | [build.py](build.py), [checks.py](checks.py), [corpus.py](corpus.py), [semantics.py](semantics.py), [measure.py](measure.py) |

Keep the same source accepted by the pinned seed and by Thorn itself.
Change a check and add a positive and negative control; change emission
and test actual executed behavior. The pinned Rust source must not be
silently replaced by the changing checkout. Don't commit generated C,
ELFs, toolchains or benchmark fixtures.

**Limits:** No automatic fallback to the optimizing compiler. The
[hosted v1 parser cursor notation](../spec/thorn.md#parser-cursor-rules-hosted-v1)
is not accepted by this standalone snapshot. The compiler sources continue to
use syntax accepted by the pinned seed. The standalone
CLI does not implement every command-line option (notably `--dev`), the
normal artifact cache or network fetching. Use local package images. Builds
will not replace a different existing output: use a fresh name with `-o`.
This compiler uses GNU C extensions and Linux process and path facilities;
an ordinary cross-platform CI pass is not a bootstrap pass elsewhere.
See the [decision and measured differences](../docs/decisions/phase-11.md).
