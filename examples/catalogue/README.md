# Offline lap catalogue

Keep the laps from a race in a local SQLite database. You can close the
program, ask for the fastest lap later and export the data for another tool.
The [importer](src/storage.th) and [log decoder](src/laplog.th) are Thorn.
They read and validate one record at a time, not the whole file.

Use the current native Thorn CLI and a C compiler. The application loads
the system SQLite 3 library at first use; no SQLite service, headers,
compiler plugin, private package host or network required. Target desktop
environments: Linux x86-64 (glibc 2.34+, `libsqlite3.so.0`), Windows x64
(Windows 10/Server 2022 or later, system `winsqlite3.dll`), macOS arm64
(`/usr/lib/libsqlite3.dylib`). If the required library or symbols are
missing, opening the database returns an error. No fallback installation.
See [the evidence and coverage limits](../../docs/decisions/phase-16.md).

## Try it

In this directory, with a fresh database and output names:

```sh
thorn check
thorn test
thorn build
./target/catalogue migrate race.db
./target/catalogue import race.db csv laps.csv
./target/catalogue summary race.db
./target/catalogue best race.db Vega
./target/catalogue export race.db jsonl laps.jsonl
./target/catalogue migrate copy.db
./target/catalogue import copy.db jsonl laps.jsonl
./target/catalogue export copy.db csv copy.csv
```

On Windows use `.\target\catalogue.exe`. Use simple relative paths and
ASCII arguments on systems whose command-line encoding isn't UTF-8;
the *contents* of the files are always strict UTF-8.

The first import prints `committed 3`. The fastest Vega lap is
`{"lap":2,"ms":72105}`. Each command starts a fresh process. `summary`
returns one JSON object per car (count, best and sum of milliseconds),
sorted by name. `best` orders by time then lap number. These queries use
SQLite, not data retained from the import. The v2 covering index is
`(car, ms, lap)`. Exports sort by car then lap number; they preserve values,
not source order, quoting or whitespace.

## File contract

- CSV: exact header `car,lap,ms`, then one record per lap. Standard comma
  and doubled double quotes, quoted line breaks supported. Last record
  `end,N`, where N counts only lap records. A car can itself be named
  `end`: a lap has three fields, not two.
- JSON Lines: no header. One object per line, e.g.
  `{"car":"Vega","lap":2,"ms":72105}`, exactly these keys in any order.
  End with `{"end":1}` for that one-row example. The two numbers are
  JSON integers, not strings or float/exponent forms.
- Both: UTF-8, no BOM. Each record ends in LF or CRLF, **including the
  last one**. Maximum 4,096 bytes per record including its terminator.
  Use canonical decimal integers (no leading plus signs or extra zeros).
  Lap numbers are 1–1,000,000,000, times 10,000–1,200,000 ms. Names have
  1–128 Unicode scalars and no NUL. There is no case folding or Unicode
  normalization: decomposed and precomposed spellings remain distinct.
- An import appends laps. A duplicate `(car,lap)` anywhere, invalid field,
  malformed encoding, missing or incorrect trailer, or extra input after
  it aborts the whole import. The count detects a missing tail even if a
  truncation ends at a valid newline; it is not a checksum. Pass `-` as the
  input file for a pipe; close the sender after the end record.

## Recovery and schema changes

Only use a dedicated, trusted local catalogue file. The catalogue rejects
`:memory:` because a fresh process could not reopen it. Pause writers before
changing schema. Never copy an open database file or discard its journal.
Use the SQLite backup API or, if installed, the SQLite shell to **make
a fresh backup**. For example, using paths that do not already exist:

```sh
sqlite3 race.db ".backup 'before.db'"
sqlite3 before.db "PRAGMA integrity_check; PRAGMA user_version;"
sqlite3 before.db ".backup 'trial.db'"
./target/catalogue migrate trial.db
./target/catalogue summary trial.db
```

Expect `ok` and version 1 or 2 from the checks. Compare the summary and
representative records before switching to the migrated file. Version 1
creates the identifying table and lap table; version 2 adds the index.
`migrate` initializes an empty database or applies missing migrations in
one transaction. It refuses unknown versions and nonempty unversioned
databases. It is safe to repeat on the same catalogue. The program checks
a marker and version, not every property of a database edited externally.

To take a verified v2 copy back to v1, run
`./target/catalogue downgrade trial.db`. It drops only the index and sets
the version to 1 in a transaction. Inspect the rows with a v1 reader or
`sqlite3 trial.db "SELECT count(*) FROM laps;"`. Run `migrate` again
before using this v2 client. To restore, use
`sqlite3 before.db ".backup 'restored.db'"` into a **new file**. Verify
integrity and the saved row counts, then migrate that copy if needed,
verify queries and switch to it. A restored backup lacks later writes.
Retain the original, snapshot and logs until the comparison succeeds.

Each import takes one write reservation. Do not run another writer or
migration in parallel. `staged N` every 4,096 rows is **not a commit**.
On an input error nothing is added. If the process stops, reopen the
database normally so SQLite can recover. If it stopped near commit,
inspect the data first: a complete commit may have happened before
printing `committed N`. Output files use exclusive creation, not atomic
replacement. Discard a partial export on failure and choose a new name.

## Replay

From the repository root, with Python 3.11+ (standard library including
SQLite) and no user data:

```sh
cargo build --locked
python3 examples/catalogue/verify.py --thorn target/debug/thorn
# Linux only: also measure peak RSS of isolated importer processes
python3 examples/catalogue/verify.py --thorn target/debug/thorn --measure
```

The ordinary workspace test runs the first trial in temporary directories.
The Python oracle generates and checks Unicode and multiline data,
reopens each database, checks the index, imports both exports into clean
databases, tests failed imports, kills an importer mid-transaction and
checks migration, downgrade and restore. It never stops another process.
`--small` is only a reduced allocator/sanitizer aid, not a replacement for
the interruption test. See [project APIs](../../docs/projects.md#data-streams-and-sqlite).
