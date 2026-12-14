# Local telemetry collector

Make the limits for one batch explicit, save it all or not at all, and
replay the decisions that led to the result. This example uses ordinary
Thorn and a dedicated local SQLite database. It is not a change to the
default compiler, a public service, or a physical-board program.

## Try it

Build with the normal Thorn CLI and a native C compiler. Run these from
this directory, with a new database and output filenames:

~~~sh
thorn check
thorn build
./target/collector init capture.db
./target/collector ingest capture.db demo fixtures/intervals.txt 24 1000 live trace > trace.jsonl
./target/collector status capture.db demo
python tools/trace_to_input.py trace.jsonl replay.txt
./target/collector ingest capture.db replay-copy replay.txt 24 1000 logical trace
~~~

On Windows use `.\target\collector.exe` and a shell saving stdout as UTF-8.
This example requires an ASCII Windows command line, including the
executable spelling and file arguments. Use simple relative paths to omit
any non-ASCII parent directories. A non-ASCII argument is refused with
exit 2 before opening the input or database, rather than opening a
different name through the narrow Windows C startup. File contents remain
UTF-8. Linux and macOS accept UTF-8 filenames.

The status shows three intervals totalling 36,013 ms. Either committed
batch stays available across processes. Choose a new batch name to store
a replay. Reusing a committed name returns `duplicate` and changes
nothing, even if the new samples differ. `status` is read-only and can
distinguish an existing batch from an unfinished one.

To see a limit work, use a new batch name and replace `24` by `16`.
The third interval returns `exhausted` and no rows are written. A later
`status` for that name returns `found:false`. Retry under a sufficient
limit to commit it.

## File, clock, and failure rules

* **Input:** A trusted local regular file with LF-terminated UTF-8 lines.
  Each record is `sample <ms>` (10,000 through 1,200,000), `end <count>`
  (1 through 65,536, with no following bytes), or `cancel`. Numbers use
  canonical unsigned decimal. A missing trailer is incomplete even when
  the last sample ended with LF. A partial line is a read error. Do not
  edit a file while it is being ingested. Stdin, devices, pipes, and
  watching a live source are outside this example.
* **Storage:** The `BYTES` argument reserves exactly that many sample
  payload bytes: one preallocated eight-byte integer slot per retained
  interval, in multiples of eight from zero to 524,288. The checked write
  is `no_alloc` and cannot grow the vector. The native reader reserves a
  4 KiB file buffer and a 103-byte record buffer. Wire records are at most
  96 bytes including LF; the logical clock adds up to seven bytes. The
  payload budget does **not** count the fixed reader, allocator metadata,
  bounded transient objects, SQLite, disk, process overhead or the size
  of the separately saved trace. It is not a process RSS quota.
* **Deadlines:** `live` uses elapsed monotonic milliseconds; `logical`
  reads a nondecreasing integer from 0 to 600,000, then one space and the
  same record (e.g. `5 sample 12000`). The time limit can be 0 (disabled)
  or 1–600,000 ms. A complete event at or after the deadline stops
  acquisition, even if it was an end or cancel record. The timer starts
  after opening the input, and for a matching end record its check
  includes testing EOF. Cancellation is an explicit record in this
  one-owner sequence, not thread preemption. A blocked filesystem
  operation and the database publish are not interrupted by this budget.
* **Durability:** No database is opened for a corrupt, exhausted,
  cancelled, or incomplete batch. Only a completed batch enters one
  SQLite transaction. A `store_error` asks you to inspect the existing
  ledger before retrying; `committed_close_error` says the rows were
  committed even though close failed. After an interruption near commit,
  run `status` before retrying. Use a dedicated database, not another
  application's file.
* **Trace:** `trace` emits the policy and one JSON object per decision;
  both modes emit a final status. The replay helper uses only saved
  timestamps and records. It refuses causes needing unrecorded input or
  I/O conditions, including an unreadable line, backward clock, or extra
  data after the footer. A live trace that reaches a timestamp beyond
  600,000 ms is useful for diagnosis but is outside logical replay.
  Storage-level results also depend on the starting database. Save traces
  locally; they contain the original record text. A missing trace footer is
  not a successful run.

## Verify

From the repository root:

~~~sh
python examples/collector/tools/verify.py --thorn target/debug/thorn
~~~

The standard-library-only harness uses its own fresh files and database.
It builds the real app, compares each decision against an independent
Python oracle, replays failures and real-clock traces, and verifies
transaction rollback and restart. The path controls verify UTF-8 names on
Linux and macOS and refusal without file changes on Windows. It runs in
the existing Linux, Windows and macOS CI matrix. See the
[Phase 23 record](../../docs/decisions/phase-23.md) for receipts and the
optional Windows trace-overhead measurement.
