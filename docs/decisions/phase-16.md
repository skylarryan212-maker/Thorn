# Phase 16: bounded data streams and a local catalogue

Status: candidate for [#94](https://github.com/skylarryan212-maker/Thorn/issues/94).
This record covers a local, single-owner application, not production web
storage or a hard memory guarantee for arbitrary SQL. [Use it](../../examples/catalogue)
or [read the APIs](../projects.md#data-streams-and-sqlite).

## What belongs in the language?

No new syntax or Cargo dependency. The v1 project compiler ships four
reusable modules. `std.stream` reads files or standard input in bounded
chunks. `std.csv` parses quoted, multiline records and `std.jsonl` frames
complete JSON values for the existing validator. Both write records too.
A list of strings in a single CSV record or a single JSON tree can still
be materialized; a whole log never has to be. Existing whole-file APIs
remain available.

`std.sqlite` supplies prepared statements, typed parameter binding,
row-at-a-time results, transactions and ordered migrations. Keeping it
compiler-shipped lets any native project use it without enabling a private C
bridge or executing a dependency build script. This is not a new external
package distribution or a copy of SQLite. The [host adapter](../../compiler/runtime/sqlite.c)
loads the native operating system's SQLite 3 ABI once, on demand. Supported
symbols and the exact platform paths are explicit. The normal compiler
only includes data adapters when imported; the experimental Linux bootstrap
carries them in its existing host support unit.

## Ownership and failure semantics

- The app bridge now accepts borrowed `[u8]` and copied `[u8]!str`
  results alongside `[f32]`. The producer's release callback runs once on
  success, error, empty and malformed returns. The experimental compiler
  creates a temporary contiguous view of its boxed byte list; neither
  backend keeps a foreign pointer. C code and library loading remain
  trusted boundaries, not a sandbox.
- Successful opens allocate a fresh, checked integer ID, not a host pointer
  or a recyclable slot number. Aliases are invalid after close. Callers own
  cleanup. Handles are neither transferable to worker code nor a permissions
  system. Use from a single owner thread, with at most 32 streams, eight
  connections and 32 prepared statements. No thread pool or async access.
- Bindings follow [SQLite's transient-copy contract](https://sqlite.org/c3ref/bind_blob.html).
  Read a [column](https://sqlite.org/c3ref/column_blob.html) before moving
  the cursor. Integer reads avoid implicit text conversion. Reset also
  [clears bindings](https://sqlite.org/c3ref/clear_bindings.html) so a
  missing bind cannot silently reuse the last row. A statement must be
  finalized before closing its database.
- `using` finalizes the statement on either returned result;
  `transaction` attempts rollback on returned errors and on commit
  failure. Callbacks must not commit, close or otherwise take over these
  resources. Use trusted migration text. These helpers do not trap a
  program exit; recovery after process termination is SQLite's job.
- The flagship holds one `BEGIN IMMEDIATE` transaction for the full
  import, checks the record count and EOF, finalizes the insertion and
  closes the stream before commit. A truncated log at a line boundary is
  rejected too. After a failed import, reopen the database rather than
  editing its files. The [walkthrough](../../examples/catalogue#recovery-and-schema-changes)
  covers backup, recovery, index-only downgrade and restoring to a new
  file. Use a local filesystem that supports SQLite locking and journaling.

## Evidence

Linux x86-64, native GCC 14.2, Rust 1.92.0, Python 3.12, system
`libsqlite3.so.0` 3.46.1. Python's independent reader used SQLite 3.53.1.
Base [18e4e53](https://github.com/skylarryan212-maker/Thorn/commit/18e4e537948dc0aeef3ca2072f3f3a1d1cc64926).
Commands are from the repo root on a clean checkout after tool and
[fixture setup](../../README.md#reproduce-the-research).

```sh
python3 bench/prepare_large.py
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
THORN_CC=gcc cargo test --locked --workspace
THORN_CC=gcc cargo build --locked
THORN_CC=gcc python3 examples/catalogue/verify.py --thorn target/debug/thorn --measure
THORN_CC=gcc python3 examples/pitwall_pool/tools/verify.py --thorn target/debug/thorn
(cd examples/pitwall_pool && THORN_CC=gcc ../../target/debug/thorn test)
python3 -u bootstrap/build.py --out /tmp/new-catalogue-proof --verify
python3 examples/catalogue/verify.py --thorn /tmp/new-catalogue-proof/stage2/thorn
(cd examples/pitwall_pool && /tmp/new-catalogue-proof/stage2/thorn test)
```

- Formatting, Clippy and the workspace passed (172 passed, one optional
  browser test ignored); both Pitwall tests and the loopback lifecycle
  check passed. The default CLI and the independent stage-2 CLI each
  built the catalogue and passed the full 4,102-lap trial described
  below, including interruption and subsequent recovery.
- Standalone bootstrap: stages 1–3 produced identical C and identical
  CLI bytes (CLI SHA-256
  `7494d203cde5d5dc0d2463e9b23ea5394fadd6e1950573bff6eaa579107305af`
  on this host). Stage 2 passed its project, diagnostic, output,
  no-allocation and golden suites, 46 exact primary diagnostic controls
  and the two Pitwall tests. The 1,275-source corpus had 647 valid
  accepts and 628 rejections matching the full structured diagnostics.
  All 274 execution fixtures passed, including 38 benchmark cases. This
  checks behavior, not compilation or runtime speed.

The reduced catalogue replay, both native buffer ownership tests and
the no-allocation/native-call rejection check passed with the debug
allocator and with combined sanitizers.
The two additional **release golden** sanitizer runs below used the same
Phase 16 compiler changes on `175aab8`, before the Pitwall example (#100)
and numbered text optimizer (#99). Those earlier sanitizer runs are not
evidence about the optimizer.

```sh
THORN_CC='gcc -DTHORN_DEBUG_ALLOC' cargo test --locked --test projects native_
THORN_CC='gcc -DTHORN_DEBUG_ALLOC' python3 examples/catalogue/verify.py --thorn target/debug/thorn --small
export ASAN_OPTIONS=detect_leaks=0
THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie' cargo test --locked --test projects native_
THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie' python3 examples/catalogue/verify.py --thorn target/debug/thorn --small
THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie' cargo test --locked --release --test golden
THORN_CC='gcc -fsanitize=undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie' cargo test --locked --release --test golden
```

The [replay](../../examples/catalogue/verify.py) uses a fresh project,
builds through the CLI, checks all byte values, UTF-8 boundaries, newlines,
quoted fields, ordered query results, a covering-index query plan and
ordered exports against Python's CSV, JSON and independently computed
aggregates. It reimports both formats, each into a new file. For the
4,102-lap trial, a separate importer stages at least 4,096 **new** laps
from a pipe. The harness terminates that child before sending a trailer.
A fresh process reopens the database, and the previous rows, query
answers and integrity check must still match. Failure cases also cover
bad encoding, malformed/truncated records, duplicate keys, unsupported
schema versions and rollback of a failed migration. The smaller debug
and sanitizer trials skip process termination.

### Growth check

The Linux [measurement helper](../../examples/catalogue/tools/peak.c)
starts a new importer for each size and uses `wait4` on that child.
This excludes compilation, fixture generation, the Python oracle and
other processes. Same six names, increasing lap count, one transaction,
a requested 512 KiB SQLite page cache, memory mapping disabled, temporary
tables configured to use files. Each run also checks the summary and
indexed best result in new processes.

| Laps | Input bytes | Database bytes | Importer peak KiB |
|---:|---:|---:|---:|
| 4,096 | 87,664 | 188,416 | 2,188 |
| 65,536 | 1,474,402 | 2,981,888 | 2,444 |
| 524,288 | 12,297,065 | 24,915,968 | 2,444 |

The input grew about 140×. The measurement guard allows 4 MiB growth
over the first sample for allocator and host variation. This is a
regression screen for this workload, not a universal bound. File cache,
journal and filesystem space are not charged as process RSS. Other
queries, record sizes, collations and platform SQLite builds can behave
differently. A transaction can need substantial temporary disk space and
blocks other writers; this example prioritizes all-or-nothing recovery.

### Limits and next checks

The same [integration test](../../compiler/tests/catalogue.rs) runs on
the existing Ubuntu/GCC, Windows/Zig and macOS/Clang CI workers. Native
Windows and macOS, and optional Zig/Node browser checks, were not run
locally. Confirm those CI results on the final revision before closure. Linux is the only measured RSS target and the
only standalone compiler target. No claims about device power failure,
network filesystems, public deployments, concurrency throughput or
arbitrary database schemas. The external Phase 13 installation trial
and Phase 7 service review remain separate.

## Independent review

A separate OpenAI reviewer checked [#105](https://github.com/skylarryan212-maker/Thorn/pull/105)
at `6d562df` against `34ff605` in a fresh checkout. Two fixes followed:

- SQLite diagnostics could be clipped inside a UTF-8 scalar. Two out of
  four long, non-ASCII table names produced a generic native text error
  instead of the missing-table diagnostic. Clipping now stops on a scalar
  boundary and marks truncation. All four kept the SQLite code and message.
- SQLite opens a new, empty database for `:memory:` even when creation
  was not requested. `existing` and the persistent catalogue now reject
  that name. Applications can still opt in with `open(":memory:")`.
  Regressions cover both fixes in the desktop fixture.

On the corrected Linux x86-64 code, the release CLI built and ran the
walkthrough, including the 72,105 ms best lap for Vega. The 4,102-row
fixture recovered the committed rows after interrupting the next import.
The same growth check measured 2,184 / 2,432 / 2,432 KiB. An independent
fixture imported 458 rows in each format and checked both exports for
each import against the original values. It included quoted line breaks,
control characters, combining marks, supplementary-plane characters and
128-scalar names. A 4,096-byte JSON line passed; 4,097 bytes failed.
Separate tests verified rollback on a deferred foreign key failure at
commit, statement reuse after a failed step and reset, and rejection of
stale handles and missing bindings.

Before integrating #103, the corrected checkout passed formatting,
strict Clippy and the workspace suites in batches (175 passed, one
optional browser check ignored). The native buffer and no-allocation
checks and 36-row catalogue replay passed with the debug allocator and
ASan/UBSan, with leak detection off. Rebuilt stages 1–3 matched the
hashes above. Stage 2 passed the full catalogue recovery test. Both
compilers passed separate 65,536-byte stream, CSV and JSON Lines and
1,024-field CSV limits with over-limit controls.

Integrating main at `a64e97b` changed separate code generation lines
and added a zip test. Applying the original Phase 16 diff to this base
reproduced the automatic merge tree exactly, before the review fixes.
Formatting, strict Clippy, direct zip, native bridge and catalogue tests
were rerun on the integrated Linux code. The growth and sanitizer runs
above were not repeated for #103. Require CI on the final revision,
including Windows and macOS. No device power-loss or multi-writer claims.
