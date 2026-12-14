# Phase 17: operating a team telemetry API

**Implementation preview, independent operator trial pending.** [Paddock](../../examples/paddock) is a
single-host Linux x86-64 deployment. An independent human operator still
needs to [deploy, upgrade, roll back and report](../../examples/paddock#independent-operator-trial)
in [#114](https://github.com/skylarryan212-maker/Thorn/issues/114). Keep the Phase 17 tracker
[#106](https://github.com/skylarryan212-maker/Thorn/issues/106) open until then.
Automated checks do not meet that gate. No public listener, real credentials
or public package is required.

## Design

Extend the [Phase 7 pool](../tasks.md#request-streams) and
[Phase 16 SQLite adapter](../projects.md#data-streams-and-sqlite) rather
than implement a second scheduler, database driver or TLS stack. No new
syntax, compiler dependency or default target. A Thorn handler now reads
complete, bounded lines while an upload is in progress. It can commit a
validated batch or return an error and roll it back. The database key is
(team, lap); the client does not choose its team in a query or row.

Nginx checks client certificates from a dedicated external issuer, maps
known subjects and replaces incoming headers. It sends requests to an
owned private Unix socket. The example uses disposable identities, not
a live identity directory. A same-account process is trusted. See the
[limits and operating model](../../examples/paddock#trust-and-operating-limits).
Keep the API and schema versions separate: the second binary adds latest
lap lookup under the same schema. Draining before switching binaries lets
the earlier one read the newer writes without rewinding the database.

## Phase 7 review

I read [#69](https://github.com/skylarryan212-maker/Thorn/issues/69) and
traced the existing worker paths from `20c120b` before extending them.
This is the implementation-side account, not independent sign-off on the
new changes. Recheck these paths on the candidate and its native matrix.

- **Effect boundary.** [The checker](../../compiler/src/task_check.rs)
  follows resolved calls, closures and built-in callbacks; it rejects
  managed captures, globals, arbitrary host calls, nested worker scopes
  and dynamic dispatch. A streaming handler may use the built-in SQL
  adapter and request operations, not arbitrary native functions. A
  function reachable from different scopes needs separate checks by
  (specialization, scope). The [regression](../../compiler/tests/tasks/mod.rs)
  reaches a shared helper in both orders and tests ordinary HTTP too.
  The [bootstrap](../../bootstrap/engine.th) tracks the scope as well.
- **Ownership.** [Generated workers](../../compiler/src/codegen/tasks.rs)
  copy the unmanaged environment and validate and copy the input text.
  The receiver consumes it or the adapter releases it. Result bytes
  are copied out before dropping the local value. A map assigns
  disjoint result slots; the first failure wakes a blocked producer,
  and the owner collects or drops outputs only after joining.
- **Queue and shutdown.** [The runtime](../../compiler/runtime/tasks.c)
  changes admission, FIFO, active and terminal counts under the group
  lock. The service rejects excess work rather than queuing bodies.
  Snapshots check that accepted equals queued + active + rejected +
  completed + invalid + expired + cancelled + failed. The monotonic
  deadline starts at acceptance; waiting in the FIFO consumes budget.
  POSIX signals request drain and then cancellation via a lock-free
  atomic. Windows uses explicit controls. Partial start and normal
  shutdown both join started workers before releasing group storage.
  The Linux lifecycle replay passed 12 iterations including queued
  cancellation, overload, deadlines, signal drain and blocked reads.
- **Early replies.** #69 recorded an intermittent Linux reset during
  queued cancellation. Closing with unread input can lose an early
  response; this is a plausible mechanism, not a confirmed attribution
  to that run. POSIX now uses the existing Windows pattern too: half-close
  and briefly drain nonblocking rejected or unread connections (32 slots,
  100 ms grace, one 4 KiB read per pass). Full slots close immediately.
  Delivery to a broken peer is still best effort. Separately, the
  loopback upgrade rehearsal hit a Linux port-reuse error; explicit
  nonzero ports now use `SO_REUSEADDR` on Linux and restarts passed.
- **Request cleanup.** The owner binds the [SQLite API](../../compiler/runtime/sqlite.c)
  before threads start and checks threading support. Connections,
  statements and scratch are thread-local with unique atomic IDs.
  Unreleased handles cause a failed response; finalize and close roll
  back any unfinished transaction. Tests left a statement and transaction
  open 40 times on one worker, then checked that the next request saw
  the original row count. A completed commit cannot be cancelled.
- **Limits.** The pre-change [#105 native jobs](https://github.com/skylarryan212-maker/Thorn/actions/runs/49175299122)
  passed the Pitwall lifecycle on Linux/GCC, Windows/Zig and macOS/Clang.
  Those results are not a run of this PR. A clock, allocator or thread
  creation failure was not deliberately induced. A checked trap can
  still end the process. Cancellation cannot preempt an uncooperative
  callback, a blocking OS call or SQLite. No cross-platform Paddock
  deployment or exhaustive scheduling claim.

## Independent review

A separate OpenAI reviewer checked [#109 at 1a7fc220](https://github.com/skylarryan212-maker/Thorn/commit/1a7fc220544dc22eadaf7f32ccbfb59bbb728fe9)
against `0e1df810`, then integrated the test-only update in `0feb9315`.
The review followed resolved callbacks through both compilers, message
ownership, queue and deadline accounting, early replies, cancellation,
joins, request-local SQL cleanup, proxy identity mapping, role checks,
and the two-version operator guide.

**Fix:** an exact handler capturing just an integer passed the default
checker but failed in the bootstrap compiler. The HTTP adapter wraps the
handler in another closure. The bootstrap now checks the nested capture
types and reconstructs private boxes on the worker instead of retaining an
owner's box. Managed fields still fail the check. The [project test](../../compiler/tests/tasks/mod.rs)
checks both outcomes and the [service test](../../examples/paddock/tools/verify.py)
executes a capturing handler.

On the corrected Linux code:

- The default CLI passed 29 project tests (one optional browser test
  skipped); both compilers passed all six task tests and agreed on eight
  additional capture and effect checks. Stages 1–3 matched byte for byte
  for C and executable. A four-worker replay checked 4,096 nested record,
  tuple and function snapshots per compiler. The stage-2 emitted C also
  passed that replay under the debug allocator and separately under GCC
  ASan/UBSan with float-cast checks and LeakSanitizer off.
- Each compiler served 12 concurrent-fixture requests, including an
  exactly 4,096-byte UTF-8 line, a full 8 MiB body and reads spanning
  multiple windows. Both passed the local Nginx mTLS, SQL cleanup and
  rollback rehearsal. The default CLI's 1 KiB / 2 MiB / 6 MiB replay
  reached 2,320 / 2,328 / 2,332 KiB backend high-water marks.
- Three additional Pitwall lifecycle iterations passed on the unchanged
  service runtime. No new speed comparison was made. The [initial CI
  run](https://github.com/skylarryan212-maker/Thorn/actions/runs/49179221322)
  passed Ubuntu's private-socket step; local checks used explicit test
  loopback. Recheck Linux, macOS, Windows and bootstrap on the **updated**
  revision. No local Unix-socket plus Nginx test, ThreadSanitizer or
  independent human deployment. The code review does not close #106.

## Verification

Local host: Linux 6.18.64 x86-64, AMD EPYC 9V74, GCC 14.2, Rust 1.92.0,
Python 3.12.16, OpenSSL 3.5.10 and Nginx 1.26.3. Both services used
system SQLite 3.46.1. Python checked final rows with SQLite 3.53.1.
The local environment disallows Unix sockets. Only the explicit,
disposable `--trial-loopback` fixture was used locally, with a real
Nginx mTLS proxy and test-only identities for TLS checks. **Do not
expose that fixture.** Normal `serve` never falls back to TCP. The
Linux CI step uses the private socket, without Nginx or TLS dependencies.
A native private-socket deployment with Nginx is still an operator gate.

The application was rechecked from clean staged sources after integrating
the independent pair-heap change at `0e1df810`. The ordinary compiler's
format, lint, build and Paddock TLS/bulk rehearsal passed. Timings below
remain from the original paired run; no remeasurement is inferred.

- The two packaged candidates each ran `thorn check`, `test` and `build`.
  The harness waited for one uploaded line to be consumed before sending
  the second, and proved an incomplete batch wasn't visible. It checked
  invalid UTF-8, long/unfinished rows, a disconnect during upload, writer
  contention, missing database, restored reads/writes, expiry, request
  cleanup, role and team isolation, wrong or missing identity, restart
  and upgrade/rollback. With one worker held and two FIFO slots, a burst
  filled exactly those bounds, excess requests got 503 and accepted ones
  drained. No claims about sustained overload or long-term availability.
- The same automated lifecycle and TLS checks passed with Thorn's debug
  allocator and separately with GCC AddressSanitizer + UBSan, including
  float-cast checks (LeakSanitizer disabled). These are focused service
  checks, not a full instrumented corpus or a ThreadSanitizer run.
- The standalone bootstrap from the pinned `44db0ca` seed produced
  identical generated C and CLI digests for stages 1–3. Stage 2 passed
  self/edited-compiler, project, golden and ordinary corpus checks:
  648 accepted, 631 rejected with exact structured diagnostics, 274
  behavior checks. Stage 2 also built both service versions and passed
  the same TLS/lifecycle rehearsal. Optional Zig/Node browser coverage
  was not run locally. The default compiler remains Rust.

## Paired service results

Frozen on this implementation over `cef981d` before the independent
pair-heap optimization (#101). [Replay harness](../../examples/paddock/tools/compare.py)
and [Rust service](../../examples/paddock/tools/peer.rs). This is a
single-host end-to-end diagnostic, not an isolated language ranking.
The tester, proxy and database share the host; a shared timing lock
excluded coordinated builds, not all scheduling noise. Order alternates
within pairs rather than randomizing an official scorecard.

Four persistent HTTPS clients, two teams, four workers, 16 queued,
five-second budget. Each eight-request cycle: one 64-lap write, four
best and three latest lookups. Nonwinning times alternate to exercise
updates. Both servers use the same mTLS proxy, schema, indexes, parameter
binding, WAL, synchronous FULL, 100 ms busy timeout, one connection per
request and one transaction per upload. Thorn uses its standard GCC
`-O2` build. The Rust `-O` peer uses a bounded std pool, buffered parsing
and the system SQLite C ABI. It implements the timed routes and health,
not the operator console or long-running lifecycle. Its I/O timeout
mechanism differs; no timed request reached a deadline.

Every observed status and decoded response matched, as did the 128
persisted rows after each block. Preflight included rejection and rollback
of a malformed upload. Connection warm-up, preflight, post-load reads and
server starts were not timed. Across **307,200 timed requests**, each
backend received 153,600 requests including 19,200 uploads. All Thorn
blocks peaked at four active and four queued, with no failed, expired,
rejected, invalid or cancelled work and no 5xx responses.

| Block in order | Requests/s | p50 ms | p95 ms | p99 ms | Peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Thorn 1 | 5171.4 | 0.593 | 1.777 | 3.662 | 3696 |
| Rust 1 | 5015.0 | 0.605 | 1.789 | 3.624 | 3544 |
| Rust 2 | 4707.3 | 0.645 | 1.845 | 3.762 | 3608 |
| Thorn 2 | 5044.8 | 0.618 | 1.788 | 3.592 | 3888 |
| Thorn 3 | 5221.1 | 0.585 | 1.771 | 3.645 | 3856 |
| Rust 3 | 4786.6 | 0.651 | 1.828 | 3.709 | 3644 |
| Rust 4 | 4751.9 | 0.648 | 1.839 | 3.709 | 3612 |
| Thorn 4 | 4746.5 | 0.682 | 1.852 | 3.093 | 3636 |
| **Thorn median** | **5108.1** | **0.606** | **1.783** | **3.619** | **3776** |
| **Rust median** | **4769.3** | **0.647** | **1.834** | **3.709** | **3610** |

38,400 requests per block, 7.35–8.16 s each. Each percentile uses nearest
rank on client-observed round trips, including JSON checks. Medians use
the four block summaries, not pooled percentiles. RAM is backend process
`VmHWM` after the block, not Nginx or client memory. Thorn handled a
similar workload at modestly higher median throughput and higher peak
memory; it did not win every block.

Separate direct, one-worker upload replay (no TLS, same process, same
lap key, 30-second deadline): 1 KiB / 128 records → 2,316 KiB high
water; 2 MiB / 262,144 → 2,324 KiB; 6 MiB / 786,432 → 2,328 KiB. Checked
each receipt, row and cumulative line count. This isolates body buffering,
not growth in unique keys, database files, worker count or WAL size.

## Reproduce

Follow the [operator prerequisites](../../examples/paddock#independent-operator-trial).
From a clean checkout, with all local paths disposable:

```sh
export THORN_CC=gcc
python3 bench/prepare_large.py
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked
python3 examples/pitwall_pool/tools/verify.py --thorn target/debug/thorn --repeat 12
T=examples/paddock/tools
ROOT=$(mktemp -d)
python3 "$T/package.py" --thorn target/debug/thorn --out "$ROOT/kit"
python3 "$T/verify.py" --thorn target/debug/thorn --bulk --tls
python3 "$T/compare.py" --kit "$ROOT/kit" --pairs 4 --cycles 1200
python3 bootstrap/build.py --out "$ROOT/stages" --verify
python3 "$T/verify.py" --thorn "$ROOT/stages/stage2/thorn" --tls
```

The commands default to Unix sockets. Only on an isolated disposable
test host, append `--trial-loopback` to Paddock verify/compare to repeat
the TCP measurements. To instrument the Paddock check, rerun its
`verify.py --thorn … --tls` with `THORN_CC='gcc -DTHORN_DEBUG_ALLOC'`,
then separately with `ASAN_OPTIONS=detect_leaks=0` and
`THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie'`.
