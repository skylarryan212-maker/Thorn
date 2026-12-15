# Try the Thorn preview with Laps

**Candidate only.** No public release is implied by this directory. These steps
are for a tester with two trusted native candidate ZIPs, their SHA-256 digests,
and the matching [thornup.py](thornup.py). The [build recipe](#prepare-a-trial)
is for maintainers, not an installation requirement.

Laps reads synthetic CSV telemetry and prints per-car JSON standings. This
trial exercises an actual compiler, two project tests, the native executable,
and a source debugging session. It does not upload your files or results.

## What you need

Use a 64-bit Python 3.12+ interpreter, a compatible C toolchain (including
headers and linker), and a local private directory on the same type of system
that produced the ZIP. No Rust, Cargo, compiler checkout, administrator
privileges or global PATH edits are needed for the trial.

| Native candidate | Archive target | Example C toolchain |
|---|---|---|
| Linux x86-64 with glibc | `x86_64-unknown-linux-gnu` | GCC (`gcc`) |
| Windows x64 | `x86_64-pc-windows-msvc` | Zig's C driver (`python -m ziglang cc`) |
| macOS Apple silicon | `aarch64-apple-darwin` | Apple Clang with command line tools (`clang`) |

These are the [native test jobs](../.github/workflows/preview.yml), not a
promise of compatibility with every OS version. Use the test runner's
toolchain or a separately trusted equivalent. For Windows the job uses
`python -m pip install --only-binary=:all: --no-deps ziglang==0.17.1` inside
its disposable environment. Use a virtual environment if you need the wheel.
For a successful install, the platform's runtime libraries must be available
and the OS must permit the binary to run; don't disable OS protections.
No cross-built package, signing, notarization, or automatic updates here.

## Install and run

1. Verify the launcher's source or SHA-256 through a trusted, independent
   channel before running it. Get the two ZIP digests from a trusted maintainer
   for the specific build and platform, **not** by hashing an untrusted download.
   Checksums detect changes, not publisher identity. Work with trusted projects
   only: the compiler and your program execute as you.
2. In an empty directory with `thornup.py` and the two ZIPs, rename the ZIPs to
   `old.zip` and `new.zip` (the names are not part of verification).
   Replace both hash placeholders with the 64 hex digits for the
   corresponding archive. On Unix use `python3` in place of `python` if needed.

**Linux / macOS (Bash)**

```bash
export THORN_HOME="$PWD/tools"
old_sha='REPLACE_WITH_OLD_SHA256'
new_sha='REPLACE_WITH_NEW_SHA256'
python -I thornup.py install old.zip "$old_sha"
python -I thornup.py new laps 0.1.0-preview.1
cd laps
THORN_CC=missing-native-tool python -I ../thornup.py exec doctor   # expected failure with remedy
```

**Windows (PowerShell)**

```powershell
$env:THORN_HOME = Join-Path (Get-Location).Path 'tools'
$old_sha = 'REPLACE_WITH_OLD_SHA256'
$new_sha = 'REPLACE_WITH_NEW_SHA256'
python -I thornup.py install old.zip $old_sha
python -I thornup.py new laps 0.1.0-preview.1
Set-Location laps
$env:THORN_CC = 'missing-native-tool'
python -I ../thornup.py exec doctor  # expected failure with remedy
$env:THORN_CC = 'python -m ziglang cc'
```

If the install reports a different version, target or digest than expected,
stop and check the candidate with its maintainer. If `doctor` still fails after
the deliberate failure, check your C toolchain selection, headers and linker.
`THORN_CC` takes a space-separated command, not a quoted executable path.
`check` can run without a C toolchain.

**Both shells, in the new project**

```text
python -I ../thornup.py exec version
python -I ../thornup.py exec doctor
python -I ../thornup.py exec check
python -I ../thornup.py exec build
python -I ../thornup.py exec test
python -I ../thornup.py exec run -- fixtures/laps.csv
python -I ../thornup.py exec debug --break src/timing.th:5 -- fixtures/laps.csv
```

Expect `thorn 0.1.0-preview.1`, a successful compile/link/run probe, two tests
passing and a JSON result: **Vega** leads with three laps, best 71,425 ms,
mean 72,248 ms; Comet's best is 72,190 ms. You can also run the built program
directly: `./target/laps fixtures/laps.csv` or
`.\target\laps.exe fixtures/laps.csv`.

At the debugger prompt:

1. Enter `where`. The live call chain is `timing__row`, `timing_standings`,
   `timing_report`, `main`. The parser hasn't split this row yet.
2. Enter `step` to reach the column-count check at `src/timing.th:6`.
3. Enter `continue` to finish without stopping on later rows. The same JSON
   goes to stdout, separately from the debugger on stderr.

This is one breakpoint per invocation in a supported sequential v1 project,
not optimized debugging. See [scope and limitations](../docs/decisions/phase-13.md).

## Upgrade just this project, then roll it back

For an extra check, append a line containing `# my local edit` to
`src/timing.th`. Keep both installations. Run the following from `laps`:

```text
python -I ../thornup.py install ../new.zip "$new_sha"
python -I ../thornup.py exec version
python -I ../thornup.py pin 0.1.0-preview.2
python -I ../thornup.py exec version
python -I ../thornup.py exec test
python -I ../thornup.py exec run -- fixtures/laps.csv
python -I ../thornup.py rollback
python -I ../thornup.py exec version
python -I ../thornup.py exec test
```

The displayed version should go **.1 → .2 → .1**. The second installation
alone does not switch the project. Check that your local edit survived.
The launcher uses the nearest `thorn.toml` and its sibling
`thorn-toolchain.json`. Commit that pin to share the selection. It records
one previous version, not your program files, vendor lock, C toolchain, or
a binary digest. Each machine needs the matching trusted installation.
A direct `thorn` invocation bypasses the launcher and does not enforce the pin.
To adopt the launcher in an existing project, run `python -I /path/to/thornup.py pin VERSION` there.

The launcher defaults to `~/.thorn-previews` without `THORN_HOME`. Neither
uninstall nor cleanup is automatic: keep the old version as long as any
project needs rollback. Trial files and the two installs live under the trial
directory above. Ordinary platform temp files and compiler caches use their
[normal locations](../README.md#try-it).

## Outside trial record

A tester not on the compiler team should follow this page without private
coaching. Record OS, architecture, Python/C tools, both installed versions and
reported source commits; whether missing-tool advice was actionable; build,
test, Vega result, breakpoint, stack and step; upgrade and rollback result;
and any unclear steps. Report the observations, not a raw debugger transcript:
it includes source text. Redact private data, paths and native-tool output. Report via the agreed maintainer
channel or [#85](https://github.com/skylarryan212-maker/Thorn/issues/85).
An automated run or AI review does not fill this role.

## Prepare a trial

Build on the target OS from a **reviewed, clean Git checkout** with Git,
Python 3.12+, Rust/Cargo 1.92.0 and normal native build tools. Choose a new
output directory outside the checkout. Do not reuse a version for different
published bits. For a disposable rehearsal:

```sh
python preview/package.py 0.1.0-preview.1 ../trial
python preview/package.py 0.1.0-preview.2 ../trial
```

Each command builds a native compiler from tracked sources at HEAD with
Cargo offline and prints the local ZIP digest. Provide the tester with
`preview/thornup.py`, the two ZIPs and independently authenticated digests.
These example identifiers are separate builds from the same source; this
tests switching the actual compiler, **not** migration across language changes.
Nothing here publishes anything. To rehearse in an isolated temporary directory
without keeping artifacts, run `python preview/verify.py`.

For an opt-in [release rehearsal](RELEASE-REHEARSAL.md) across three actual
compiler revisions, keep the original project fixtures and test two
upgrades plus rollback. It does not publish a release or replace the
independent preview trial above.
