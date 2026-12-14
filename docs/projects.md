# Thorn projects

From a checkout with Rust, Cargo and a C compiler ([setup](../README.md#try-it)):

```sh
cargo install --locked --path compiler
thorn new race-day
cd race-day
thorn check --library --diagnostic-format=json
thorn test
thorn run -- Vega
thorn build
thorn fmt --check
```

The result is `Hello, Vega!`. Run `target/race_day` (`target\race_day.exe` on Windows)
without Thorn installed. The compiler embeds the standard library. There is
no global package installation step, C compiler at runtime or automatic dependency fetch.

**Project or file?** With no file argument, commands look in the current
directory and its parents for `thorn.toml`. A project opts into v1. From a
subdirectory, `thorn run -- path` still resolves the argument in the project root.
`thorn run file.th` remains a standalone file command; it does *not* load a
project. File commands default to v0 unless passed `--v1`. `emit-c` is a file command.

## Native tools and source debugging

Use `thorn doctor` to compile, link and run a fixed probe without building your project. In `examples/laps`, run `thorn debug --break src/timing.th:5 -- fixtures/laps.csv`. Enter `where`, `step` and `continue` at the prompts. This opt-in debugger supports single-threaded project applications without a user native bridge, stdin or `no_alloc`. It does not overwrite a release build. See [the preview walkthrough](../preview/README.md) and [full limits](decisions/phase-13.md).

## Read-only project queries

Run `thorn query symbols PREFIX` or `thorn query deps` inside a project to see checked declaration locations, inferred types and verified local dependency versions. Keep the `snapshot` and `id` from a result when requesting references or an in-memory rename preview. The tool won't edit files, run packages or see unsaved editor buffers. See [the Strategy replay](../examples/strategy) and [protocol and limits](decisions/phase-19.md).

For repeated saved-file edits, try `thorn session`. Type `check`, `build` or `test` and the tool reloads the project and verifies pins for that operation. It reuses only bounded, exact file lexing in memory, not types or the import graph. Run `thorn session --dev` or `thorn build --dev` for a fast, unoptimized native build in `target/dev-build`; test release behavior with the ordinary profile. Existing builds, editor actions and browser targets are unchanged. [Guide and comparison](../examples/edit_loop/README.md).

## Runnable examples

Run these from the checkout after installing the tool:

| Directory | Try | What to inspect |
|---|---|---|
| [catalogue](../examples/catalogue) | `thorn test`, `thorn build`, `./target/catalogue migrate race.db` | Incremental CSV and JSON Lines import into SQLite, recovery and indexed queries |
| [collector](../examples/collector) | `thorn build`, then follow the local trace replay | Bounded sample storage, cooperative deadline and cancel, transactional restart and deterministic diagnostics |
| [heat_grid](../examples/heat_grid#phase-21-batched-thermal-trays) | `thorn test`, `thorn build`, `./target/heat_grid batch auto` | Ordered typed CPU workers, reusable OpenCL buffers, and a tested CPU fallback |
| [icicle](../examples/icicle) | Follow the firmware and catalogue replay | Emulated RV64 startup, time and UART I/O, then validated SQLite import; no physical-board support claim |
| [lap_viewer](../examples/lap_viewer) | `thorn deps`, `python tools/package.py` | Tk desktop app and static WebAssembly browser app sharing one Thorn engine |
| [laps](../examples/laps) | `thorn test`, `thorn run -- fixtures/laps.csv` | Validated synthetic records, stable JSON summaries, recoverable errors |
| [paddock](../examples/paddock) | `thorn test`, `thorn build`, then follow the operator trial | Linux private request streams, mTLS proxy, independent team data, metrics, upgrades and rollback |
| [pitwall](../examples/pitwall) | `thorn test`, `thorn run -- 0 2` | The actual port printed first, then two HTTP requests on loopback |
| [pitwall_pool](../examples/pitwall_pool) | `thorn test`, `thorn run -- 0 3 4 32 2000` | Concurrent requests, lap summaries, overload and drain counters |
| [relay](../examples/relay) | `thorn test`, then follow the desktop or web installation steps | Shared Thorn state, editable pace settings, live laps in Chromium and an offline Windows app |
| [strategy](../examples/strategy) | `thorn query symbols burn.estimate`, `thorn query deps`, `thorn test` | Checked references and function rename on a pinned multi-package fuel report |
| [telemetry](../examples/telemetry) | `thorn build`, `thorn test`, link two native consumers | Generated C API with a library-owned native decoder |
| [bridge](../examples/bridge) | `thorn deps`, `thorn test`, `thorn run -- Vega` | Vendored source library and app-owned C bridge |

See [the comparison](../examples/compare/README.md) for reproducible tests
against other languages. They are application workloads, not the 38-task suite.

## Manifest and commands

A strict TOML subset: `[package]`, optionally `[dependencies]` last; one
double-quoted string per key, no escapes, no inline tables. Blank lines and
`#` comments are fine. Lowercase package names start with a letter and may use
digits and underscores; use three decimal integers for a version.

```toml
[package]
name = "bridge"
version = "0.1.0"
edition = "v1"
native = "bridge-v1" # optional app bridge; see library-v1 below for C exports

[dependencies]
units = "vendor/units"
```

- `thorn new NAME` creates a *new* directory. Hyphens in its name become
  underscores in the package name. An application starts at `src/main.th`.
  Modules start in `src/`: `use track.timing` loads `src/track/timing.th`.
  `std`, `pkg` and `native` are reserved project namespaces.
- `thorn new --lib units` creates a source package with `src/lib.th` instead.
  `thorn build` checks its exported functions; no binary interface or executable
  is implied. Use `thorn test` to instantiate generics. Ordinary application
  builds put the binary in `target/`. Build artifacts are disposable.
- `thorn test` checks the application builds and runs every `tests/*.th` as an
  independent program with the same source graph, in filename order. No
  discovery by function name. `panic("reason")` and nonzero exits fail a test.
  Empty suites fail. Tests and programs run with your operating system account.
- `thorn check` loads and checks the whole import closure without running
  initializers, C or tests. `--library` includes publicly named functions with
  typed parameters, and reports unresolved generics separately. See
  [coverage](../README.md#checking-library-exports). `--diagnostic-format=json`
  emits one versioned report to stdout, with a path and 1-based Unicode scalar
  positions when known, including errors from imports. Manifest/lock failures
  use the existing read-error category. Command-line usage errors go to stderr.
- `thorn fmt` formats local `src/` and `tests/` (not dependencies), or use
  `thorn fmt --v1 a.th b.th` for specific files. `--check` reports files and
  exits nonzero without writing. It uses the compact one-space layout in the
  [spec](../spec/thorn.md), preserves comments and literal spellings (including
  interpolation contents), and checks token and parse equivalence. It keeps
  physical statement breaks and does not rename variables or assume a tokenizer.
  A parse error prevents all writes; successful writes are atomic per file, not
  an atomic transaction across multiple files. Formatting in the editor and
  on the command line preserves CRLF line endings.

## Local packages

Place a reviewed **source** library below the application, for example by
running these commands from the project root:

```sh
mkdir vendor
thorn new --lib vendor/units
thorn add vendor/units
thorn deps
```

Now `use pkg.units` and `print(units.twice(21))` in `src/main.th` print `42`.
`thorn add` reads the library name from its manifest. To remove it, delete the
dependency entry and the imports, then run `thorn lock`. For a vendored
update, first review the changed files, then explicitly run `thorn lock`,
inspect the diff and commit the updated sources, manifests and `thorn.lock`
together. Neither builds nor checks rewrite pins. When there are dependencies, missing or stale pins fail the command. `thorn deps` verifies and prints the resolved set.

- Dependency paths are slash-separated local directory names using letters,
  numbers, dashes and underscores. They are relative to the declaring manifest.
  A nested package can refer to a sibling via `../sibling` within the top
  project's directory. No absolute paths, links, remote URLs or install hooks in the manifest.
  A nested `thorn.toml` marks a separate project even inside `src/` or `tests/`:
  its modules and formatting are not part of the parent project.
- Each application sees a single version/location for each package name.
  Duplicate claims, cycles, inconsistent names and missing library entries
  are errors. A direct dependency exposes its `src/lib.th`, not its internal
  modules or its transitive dependencies. Its own `use helper` loads that
  package's `src/helper.th`. Top-level values initialize once in dependency order.
- The top-level lock pins the full graph: relative locations, versions, direct
  roots and SHA-256 of each library manifest and all `src/*.th` (recursive),
  including internal modules. CRLF is normalized. This detects accidental drift,
  not trustworthiness: read dependency code before running it. Tests, compiler
  binaries, native headers and the C toolchain are not dependency pins. The
  manager has no remote registry, global resolver, native dependency hooks or
  published binary format.

## Sharing source packages

`thorn pack` and `thorn fetch` are **explicit** transfers. Ordinary `build`, `check`, `test` and `deps` never go to the network, discover newer versions, or run an installer. No central registry is required.

1. In a standalone v1 library, run `thorn check` and `thorn test`, then `thorn pack`. This writes `target/NAME-VERSION.thpkg` and prints its exact identity and SHA-256. Publish the archive separately from a trusted copy of the digest. Verify you have permission to share all included sources; keep license and attribution material alongside the archive.
2. In an application, use `thorn fetch NAME@MAJOR.MINOR.PATCH FILE_OR_HTTPS SHA256`. Use either a local regular file or a direct public `https://` URL. Obtain the 64 hex digits (optionally prefixed `sha256:`) from an independent trusted source or an already-reviewed lock. This is an integrity check, **not** proof that the source or publisher can be trusted.
3. Fetch checks the digest and declared identity before creating `vendor/NAME-MAJOR-MINOR-PATCH`. It refuses to replace an existing directory and changes neither manifest nor lock. Review the files. For a **new** dependency, use `thorn add vendor/NAME-MAJOR-MINOR-PATCH`. For an **upgrade**, fetch a distinct version, review it, change the existing path in `thorn.toml`, and run `thorn lock` explicitly. Review all changed pins. For a **restore** at the same path, do not refresh anything; run `thorn deps`. Commit the vendor tree, manifest and lock together.
4. Distribute that project for offline builds. The remote origin and curl are not needed after vendoring.

For example, from the [lap viewer](../examples/lap_viewer) directory, pack the included pace library, then try a new app. This demo uses a local archive rather than a server:

```sh
cd vendor/pace-1-0-0
thorn pack
cd ../..
thorn new demo
cd demo
thorn fetch pace@1.0.0 ../vendor/pace-1-0-0/target/pace-1.0.0.thpkg sha256:722fcdc8be29b65edfc45b8a843aaaea225aef8be755302f905dd886bdd8d285
thorn add vendor/pace-1-0-0
thorn deps
```

To test it, replace `demo/src/main.th` with `use pkg.pace` and `print(pace.clock(71425))` on separate lines. `thorn run` should print `1:11.425`.

**Format and limits.** The transferred bytes are exactly what the v1 dependency lock hashes: normalized UTF-8 `thorn.toml`, then ordered pairs of dotted module name and normalized UTF-8 source, sorted by module name. Every field starts with its byte count as an unsigned big-endian 64-bit integer. CRLF becomes LF. There are no arbitrary file paths, permissions or executable hooks. Only standalone libraries with `src/lib.th`, no `src/main.th`, no native declaration and no dependencies can be packed. Local projects can still use dependency graphs as before. Non-source files are omitted. Limit 8 MiB per archive, 1,024 modules, up to 16 components per dotted key, 128 bytes per key, portable lowercase identifiers up to 64 bytes each (no keywords or conventional Windows device names). For HTTPS, use curl with TLS support on PATH. The explicit fetch disables URL expansion, redirects and curl configuration files, times out after 60 seconds and bounds the bytes read.

## Release workspaces

Use `thorn workspace` for **opt-in** versioned projects. The ordinary
`thorn build`, `thorn.lock`, `pack`, `fetch` and local path workflow above
do not change. [Try the two-repository telemetry example](../examples/workspaces).
This is a small signed release directory, not a public registry.

**Tools and trust.** Start with trusted projects and tools. The tested host
is Linux x86-64 with GCC, OpenSSL 3 on PATH with Ed25519 support, and curl
for HTTPS. Publishing and verifying signed releases, including offline
builds, need the verifier. Local-only members and ordinary application
locks do not. Windows and macOS may ship no OpenSSL CLI or a different
implementation; installing Thorn does not install that tool. A working
native compiler on another platform does not imply the release workflow
has been verified there.

### Publisher

From a library, use `thorn workspace publish DIRECTORY PRIVATE_KEY_FILE`
to **stage files locally**. The command does not upload, build, test, execute
hooks, or manage keys. Test and review the package first; keep private keys
outside source and staging directories. The local prototype uses an
unencrypted Ed25519 key file with no password prompt. Use disposable keys
for the exercise, not production signing credentials.

Supply the consumer with the package name and **independently authenticated**
32-byte public key (64 lowercase hex digits). The directory can be served
read-only by a direct HTTPS endpoint or accessed locally. Keep the
digest-named `.threl` sources and `.thidx` signed index snapshots; make those
available before replacing the current `NAME.index`. Staging enforces one
signer per name, refuses duplicate versions and preserves earlier releases.
A signature binds package metadata to a key. It cannot tell you who owns
that key, prove freshness at first contact, or establish that the code is safe.

### Consumer

At the workspace root, create `thorn.workspace` (a **line format**, not TOML):

```text
thorn-workspace-v1
member display
member relay
member summary
publisher telemetry REPLACE_WITH_VERIFIED_PUBLIC_KEY ../releases
```

Each member is a direct child directory with a matching package name,
a normal v1 `thorn.toml` and no native declaration. A member can depend
on local library members and named publishers. Published dependencies
must come from publishers explicitly named here, never a same-named
local override. Use portable lowercase package names. Each publisher
has one trusted name, key and local directory or direct HTTPS base URL;
no redirects, inline credentials, query strings or fragments.
Paths are relative to this workspace root. Blank lines and lines beginning
with `#` are ignored. These settings are a trust decision: **review them
before any update**, including changes to names, keys and endpoints.

Under `[dependencies]`, specify exact versions (`relay = "=1.0.0"`) or
a compatible range (`telemetry = "^1.0.0"`). Only three decimal components
are supported. Caret permits updates to the right of the first nonzero
component: `^1.2.3` admits 1.10.0 but not 2.0.0, `^0.2.3` stops before
0.3.0, and `^0.0.3` admits only 0.0.3. No bare versions, prereleases or
mixing with application-local path specs. Imports remain `use pkg.NAME`.

Run these commands **from the workspace root**:

| Command after `thorn workspace` | What happens |
|---|---|
| `search NAME` | Read that configured publisher's current signed index, showing all versions and source hashes. No automatic network discovery. |
| `update` | Fetch all configured current indexes, verify trust pins and signatures, resolve one version per name across all members and transitives, and save validated assets. Preserve the previous lock before switching to the new one. |
| `restore` | Fill missing assets for the current lock by immutable digest, without consulting the latest version or rewriting the lock. Modified files are not silently replaced. |
| `deps` | Verify the complete lock against current members, keys and vendored files, and print it and its ID. Offline. |
| `inspect NAME NEW_DIR` | Write the verified release sources into a new directory for review. Changes to this copy are not build inputs. Offline. |
| `build` / `test` | Build every member or run each member's own project tests in name order. Apps appear under each member's `target/`. No dependency hooks, dependency tests, network fetch or automatic relock. |
| `rollback LOCK_ID` | Reverify and select a saved lock offline. Use its full lowercase SHA-256; the displaced lock stays available for redo. |

A build or test involving a released C adapter **refuses by default**.
After inspecting the code, use `thorn workspace build --allow-native NAME`
or `thorn workspace test --allow-native NAME`. This is explicit trust in
the selected source, not isolation. At most one package per workspace can
provide a private `library-v1` bridge. If an update selects two, it names
both and leaves the current lock in place. Only the package's own modules
may call its `native` bridge directly. Dependencies
are compiled from verified sources, not prebuilt foreign binaries. This
does not add a new ABI or a native extension sandbox. Running tests or
apps can execute their code, including any imported dependencies.

### Reproducibility and recovery

Commit the workspace manifest, members and `thorn.workspace.lock`. Keep
`thorn.vendor/` and `thorn.history/` alongside them for fully disconnected
builds and rollback. Preserve exact asset bytes and LF lock files; see
[the example Git settings](../examples/workspaces/client/.gitattributes).
The lock records member names, versions and requirements, then each selected
release's name, version, public key, source digest and signed index digest.
A different mirror for the same signed objects needs no relock. Editable
member source is tracked by your VCS, not pinned as a downloaded package.

Check the lock diff after updates. An unsatisfied graph, unavailable
publisher, bad signature or changed archive fails without replacing the
current lock. Already verified objects may remain in the cache. Rollback
does not edit source or trust policy: restore matching manifests and trusted
keys first if those changed. An incompatible update or a bad build need not
lose the last working version. Restore damaged files from known-good
copies before proceeding; a missing asset can instead be downloaded with
`restore` while its lock is current. If interrupted, first verify no writer
remains before clearing a stale `.thorn-writing` marker. Run one writer at
a time. [Format, bounds and coverage](decisions/phase-15.md).

## Browser commands

Run `thorn build --web` in a v1 application with the optional Zig 0.14.1 SDK available (`python -m pip install ziglang==0.14.1` in a virtual environment, or `zig` on PATH). This writes `target/NAME.wasm` and `target/thorn.mjs`. Copy them alongside your web page. In a browser ES module:

```js
import {run} from "./thorn.mjs";
const module = await WebAssembly.compile(await (await fetch("./demo.wasm")).arrayBuffer());
const {status, stdout, stderr} = await run(module, "input text", ["argument"]);
```

Reuse the compiled module. Each call creates a fresh instance with independent stdin, arguments and output. A nonzero program exit returns a nonzero status; load failures, resource-limit traps or unsupported imports throw. The bridge accepts a string or a UTF-8 `Uint8Array` and returns UTF-8 text; it is not a binary protocol. Byte inputs are copied at the call boundary and invalid UTF-8 is rejected. Execute expensive work in a worker rather than on the UI thread. The browser profile has no filesystem, OS/native bridge, clocks, tasks or HTTP. The web host decides which data to pass; it does not expose a DOM, network or process API to Thorn. The [lap viewer](../examples/lap_viewer) and [target limits](decisions/phase-8.md) demonstrate both paths.

For typed events and asynchronous data, see [Relay’s browser adapters](../examples/relay/web/bindings.ts) and [the Thorn state transition](../examples/relay/src/board.th). The host owns the UI, storage and polling. It submits one action to a worker, checks the returned view and keeps the previous state on error. See the [installation guide](../examples/relay) and [tested limits](decisions/phase-18.md).

## Standard modules

`json.positive_i32s(text, limit, upper)` reads a JSON array of positive
integers into `[i32]!str`. It accepts an empty array, rejects other JSON
values, and requires `limit >= 0` and `1 <= upper <= 2147483647`.
`json.positive_i32_span(text, a, b, limit, upper)` accepts the same input
as parsing `text[a:b]`; the hosted compiler does not allocate that
substring. Both follow ordinary JSON whitespace and decimal spelling
rules. Use `json.fields` when values can have arbitrary JSON types.

`collections.i32_bins(values, first, width)` returns one count for each
integer from `first` through `first+width-1`. It requires `first` to
fit in i32, a width from 0 through 1,048,576, no more than 2,147,483,647
input values, and every value to be in the interval. The standalone
compiler uses portable Thorn implementations of both helpers.

`http.serve_span(limit, workers, queue, timeout_ms, handler)` offers the
same buffered worker scope as `http.serve`. Its handler receives
`(method, target, raw, start)`, where `raw[start:]` is the body and `start`
is a character offset. Header names, framing and line endings are still
checked. The host need not build a header map or copy the body into a
second string. Use `http.serve` if the handler needs headers.


Import by name (for example `use std.json` or `use std.unicode as utf`). The
[Thorn modules](../compiler/std) contain the public APIs. Existing builtins
remain available. Errors use v1 `T!str`, `?`, `??` or `match`.

| Module | Examples and limits |
|---|---|
| `std.collections` | `chunks(xs,n)`, `distinct(xs)` and `intersection(a,b)` preserve order. `indexed`, `partition`, `binary_search` (first index or -1 in sorted input). |
| `std.strings` | `cut(text,sep)` returns `(before,after,found)`. `without_prefix`, `without_suffix`, `pad_left`, `pad_right`, `collapse`. |
| `std.unicode` | `bytes(s)` counts encoded bytes. `encode`, `decode`, `points`, `from_points`, `scalar`, `width`. UTF-8 and scalar values, not grapheme clusters or normalization. |
| `std.files` | `text(path)?`, `lines(path)?`, `save(path,text)?`. Whole-file text I/O, not atomic replacement or streaming. `save` overwrites the destination. Path limit: 4,095 UTF-8 bytes; the OS may impose a lower limit. |
| `std.stream`, `std.csv`, `std.jsonl` | [Bounded native reads and writes](#data-streams-and-sqlite), one logical record at a time. |
| `std.sqlite` | [Prepared statements, transactions and ordered migrations](#data-streams-and-sqlite) using system SQLite. |
| `std.path` | `join`, `name`, `parent`, `extension`, `clean` and `absolute`. Lexical slash paths, including `C:/folder`; not UNC or symlink resolution. |
| `std.json` | `parse(s)?` preserves number spelling. `fields(v)?`, `elements(v)?`, `text(v)?`, `quote`, `array`, `object`. `Value.kind` and `Value.raw` expose validated slices. Use the parser, not hand-created records. Rejects duplicate keys, invalid surrogate pairs and nesting deeper than 64. |
| `std.process` | `status(program,argv)?` returns the exit code; `check(program,argv)?` also fails on nonzero status. Synchronous, no shell, inherits stdio/environment. At most 1,023 arguments, no NUL; OS size and encoding limits apply. |
| `std.time` | `unix_ms()?` for wall time, `monotonic_ms()?` for intervals, `sleep_ms(ms)?` for 0 to 86,400,000 ms. |
| `std.math` | `clamp`, `lerp`, `degrees`, `radians`, `hypot`, `gcd` and `mean` (rejects empty input). Ordinary checked integer overflow rules apply. |
| `std.http` | `get(host,port,target)?`, `post(host,port,target,kind,body)?`, `listen(port)?`, `serve_one(handler)?`, `stop()`. [Synchronous example](../examples/pitwall/README.md). For concurrent dispatch use [`serve(limit,workers,queue,timeout_ms,handler)?`](tasks.md#serving-requests). For trusted proxy deployments see [`listen_private`, `serve_stream`, `body_line`, `stats`](tasks.md#request-streams). |
| `std.tasks` | [`map(inputs,workers,queue,timeout_ms,work)?`](tasks.md) on UTF-8 messages; `worker`, `cancelled`, `wait`, `cancel`, `drain`. |

## Data streams and SQLite

[Run the offline catalogue](../examples/catalogue) for a complete
transaction, indexed queries and tested recovery steps. These modules
are for native v1 projects on the synchronous owner thread. Only
`std.sqlite` is also available with request-local handles inside
[`http.serve_stream`](tasks.md#request-streams). No file or database
capabilities are added to a web build, a `no_alloc` kernel, ordinary
workers or a freestanding program. No new syntax.
All I/O operations return `T!str`. Preserve or handle the first error
*and* release owned resources, including on a returned error:

```text
use std.stream
use std.csv

count_rows(file:stream.Stream):int!str=
 n=0
 while csv.row(file,4096)?:n+=1
 n

file=stream.open("laps.csv")?
result=count_rows(file)
stream.close(file)?
print(result?)
```

- **Streams.** `open(path)?` reads a binary file. `input()?` duplicates
  standard input; do not combine this buffered reader with another
  consumer of stdin. `create(path)?` refuses to replace any existing
  file. The OS may impose a shorter path limit than 4,095 UTF-8 bytes.
  `bytes(f,n)?` returns up to n arbitrary bytes; `text(f,n)?` can take
  up to three more bytes to finish one Unicode scalar. Neither waits
  for EOF on a file longer than the requested chunk, but a pipe read
  may block waiting for those bytes. `line(f,n)?` includes the LF
  terminator and preserves any CR. It fails on a partial last line.
  Empty results signal EOF. The read limit n is 1–65,536 **bytes**.
  `put(f,text)?` and `write_bytes(f,chunk)?` accept up to 65,536 bytes.
  Check `close(f)?` for delayed write errors. Close exactly once; a
  copied handle shares cursor and lifetime. There are 32 stream slots.
- **UTF-8.** All text variants use strict decoding: no replacement,
  normalization, line-ending conversion or automatic BOM removal. A
  BOM at the start of a CSV header becomes part of that field. Bytes
  may contain NUL, as can strings, except for paths, SQL text and
  SQLite parameters or text results. After any parse, size or encoding
  error, stop and close: the read may have consumed part of a record.
- **CSV.** `row(f,n)?` returns a nonempty field list or `[]` at EOF.
  The limit applies to the entire logical record, including delimiters,
  quotes, embedded line breaks and final LF or CRLF. Empty fields and
  blank lines are data. A quote inside a quoted field is doubled; a
  quote in an unquoted field, text after a closing quote, bare CR outside
  quotes, or unfinished quotes fail. `write_row(f,fields)?` quotes every
  field and ends with CRLF. Limit 1–1,024 fields and 65,536 encoded bytes.
- **JSON Lines.** `next(f,n)?` returns `(present, value)`, distinguishing
  JSON null from EOF. One complete [`std.json`](../compiler/std/json.th)
  value per line, not a streaming parser for a single giant JSON tree.
  `write_value(f,v)?` validates the raw JSON again, rejects actual CR/LF
  within it and writes with one LF. The same 65,536-byte ceiling applies.

```text
use std.sqlite as sql

insert_one(db:sql.Database):()!str=
 sql.exec(db,"INSERT INTO readings VALUES(42)")?

demo(db:sql.Database):str!str=
 sql.migrate(db,[["CREATE TABLE readings(n INTEGER)"]])?
 sql.transaction(db,insert_one)?
 sql.scalar(db,"SELECT sum(n) FROM readings")?

db=sql.open(":memory:")?
result=demo(db)
sql.close(db)?
print(result?)
```

- **SQLite.** Requires a [system SQLite 3 library](../examples/catalogue)
  when called. `open(path)?` can create; `existing(path)?` requests a
  file without creating one. Use plain local paths, not URI filenames.
  For a fresh, temporary database use only `open(":memory:")`; `existing`
  rejects that name because no previous contents can be reopened.
  Up to eight connections and 32 live statements per process. IDs
  are runtime-checked, not pointers, access controls or linear types.
  Use only trusted database files and SQL. Do not interpolate data.
- **One statement at a time.** `prepare(db,sql)?` accepts up to 65,536
  bytes of SQL. Bind **every** parameter by 1-based index using
  `bind_text(s,i,text)?`, `bind_int(s,i,n)?` or `bind_null(s,i)?` (up to
  32 slots; use consecutive `?` placeholders). SQLite copies borrowed
  text. `step(s)?` is true for a row, false when done. On a current
  row use **zero-based** `is_null(s,i)?` and `column(s,i)?`. The latter
  copies a UTF-8 text cell or a signed 64-bit integer in decimal. NULL,
  BLOB and REAL are not implicitly stringified. The configured SQLite
  value/row limit is 1 MiB. `reset(s)?` also clears bindings. Finish
  every statement, including after errors, before closing the connection.
  `finish(s)?` consumes the handle even if it reports a prior step error.
- **Scoped operations.** `using(db,sql,fn)?` prepares, passes the
  statement to a callback returning `T!str`, then finishes it on either
  result. `exec(db,sql)?` drains rows. `scalar(db,sql)?` requires one
  row and returns its first column. `transaction(db,fn)?` begins an
  immediate transaction, calls the callback and commits on success.
  On a returned error or failed commit it attempts rollback. No nested
  transaction support. A callback owns neither the transaction nor the
  supplied handle. Avoid exits or panics; return an error instead.
- **Schema.** `migrate(db,plan)?` takes a list of versions, each a list
  of trusted DDL or data statements. It applies missing versions and
  records the new `PRAGMA user_version` atomically. Append versions, do
  not edit existing ones. Negative/future versions fail. A migration's
  initial keyword must be CREATE, ALTER, DROP, INSERT, UPDATE or DELETE;
  no leading comments. This is a guardrail for authors, not a sandbox.
  Keep backups and define reversals per application. Neither arbitrary
  SQL nor the total storage of a database has a fixed memory or disk
  budget. See [verification and limits](decisions/phase-16.md).

## Native library v1

To expose a **static C library** instead of a Thorn source dependency, create
a v1 package with `src/lib.th`, no `src/main.th`, and set
`native = "library-v1"` in `[package]`. Provide a [bridge](#native-c-bridge)
inside the library if needed. Omit the entire `native/` directory for pure
Thorn exports. An application linking the result does **not** need a Thorn
installation or its own bridge.

```thorn
label(text:str):str!str=
 if !text:return Err("label required")
 text.upper
length(text:str):int!str=text.len
```

`thorn check` and project diagnostics check the export graph without
executing C. `thorn build` calls the selected native compiler and archiver,
then links (but never runs) a probe against the public functions. Use
`target/NAME_v1.h` **with** `target/NAME_v1.a` from that successful build.
On GCC or Apple Clang, install the matching `ar` and link `-lm`; Zig uses
its own archiver. Use the same target, ABI and compatible options throughout.
Run `thorn test` for the project's Thorn tests and build the actual hosts too;
[the telemetry walkthrough](../examples/telemetry) includes both paths.

### What is exported

- Every public function defined directly in `src/lib.th` becomes a
  `th_NAME_v1_call_FUNCTION` operation. Start the names with a lowercase ASCII
  letter; use lowercase letters, digits and single internal underscores. Keep
  helpers private with `_` or put them in imported modules. No automatic
  re-export of imports, type layouts or native declarations.
- Use exactly one by-value `str` input and annotate a `str!str` or `int!str`
  result. A string success copies bytes into the output buffer. An integer
  success writes an `int64_t` and leaves the output buffer empty. With either
  result type, an `Err` copies UTF-8 error text into the same buffer without
  touching the integer destination.
- No module initializers, process I/O, host services, tasks, `exit`, `panic`
  or `no_alloc` kernels on this path. Pass data explicitly. Imported ordinary
  helpers may be generic; only instantiated code participates. Project tests
  are still separate applications. No native code in source package archives
  or automatic dependency hooks: this profile is not a registry or loader.

### Ownership and status contract

For package `NAME`, substitute `th_NAME_v1_` for the prefix below. Use a
single thread or enforce external serialization across all calls into this
library, **including release**; do not re-enter it from an adapter.

Operations use a dot as the numeric decimal separator. If needed, the
library temporarily selects that convention on the calling thread, including
during native adapter calls. Keep the default floating-point environment,
do not change the locale during a call, and return normally from adapters.
Never jump or throw across the boundary.

1. Initialize the opaque `handle *` to `NULL` and each `buffer` to `{NULL,0}`.
   `create(view, &h)` borrows exactly `view.len` bytes for the call and copies
   them. A null data pointer is valid only at zero length. Embedded NUL is
   legal; UTF-8 is checked. The maximum input is 16 MiB. Keep the original
   data readable during creation; it may be discarded or changed afterward.
2. Call an operation with the live handle and a **fresh or released** output
   slot. Integer operations take a distinct, writable `int64_t *` before the
   buffer slot. Handles can be used repeatedly. Results never borrow a
   pointer into the handle. Read exactly `len` bytes; do not depend on a NUL
   terminator. Even a successful empty text result owns a buffer.
3. Call `release(&out)` for each returned text or error, and `destroy(&h)`
   when done. Either order works. Each operation clears its slot, so repeating
   it on that **same** slot is a no-op. Do not copy owning slots, use stale
   aliases, mix different libraries' handles, mutate output bytes, or call
   the host's `free`. Non-null pointers must be valid and properly aligned.

| Status suffix | Value | Meaning |
| --- | --- | --- |
| `OK` | 0 | Result as described above, or a new handle. |
| `INVALID_ARGUMENT` | 1 | Missing required pointer, invalid null view, or occupied output slot. |
| `BAD_UTF8` | 2 | Invalid input text. |
| `ERROR` | 3 | Thorn returned an error, including a propagated adapter error. Malformed outbound text becomes an explicit UTF-8 error, never a success. |
| `NOMEM` | 4 | The handle shell or exported result copy could not be allocated. |
| `TOO_LONG` | 5 | Input exceeds the byte limit. |
| `LOCALE` | 6 | Thread numeric locale setup or restoration failed. Check the thread locale before continuing; an adapter may already have run. |

Except for `OK` and `ERROR`, slots stay unchanged. Internal runtime faults
(e.g. checked arithmetic overflow or internal allocation failure) can still
terminate the host. Adapters are **trusted native code**, not sandboxed;
pointers, lengths, lifetimes, allocator pairing and side effects remain their
author's responsibility. Native files may contribute debugging paths and
symbols to archives. Inspect what you ship.

**Compatibility.** The `_v1` suffix versions this C contract, not the package.
`TH_NAME_V1_PACKAGE_VERSION` carries the package version. Keep status numbers,
signatures, units, lifetime rules and documented result formats compatible
within a package major. Add operations in a minor release; use a new package
major and a distinct symbol prefix when breaking the API. Rebuild consumers
against the matching pair. No cross-target binaries, C++ ABI, exceptions,
arbitrary callbacks, or general foreign-memory guarantees. This is the native
Rust-built compiler profile, not the experimental bootstrap or web profile.

## Native C bridge

Only an application can set `native = "bridge-v1"`. Write one signature per
line in `native/bridge.abi`, such as `label(str):str!str` or
`scale(float,int):float`. Implement `th_user_label` or `th_user_scale` in
`native/bridge.c`. Include `"thorn.h"`; Thorn generates it with the
[ABI](../compiler/runtime/thorn_abi.h) and matching prototypes. `use native`
exposes typed functions. `thorn check` checks Thorn calls and signatures; only
a build checks that C definitions match. See the [runnable example](../examples/bridge/README.md).

| Thorn | C |
|---|---|
| `int`, `float`, `bool` argument/result | `int64_t`, `double`, `bool` |
| `str` input | `ThornView`: borrowed `const char *data` plus `size_t len` for **this call only**. May contain NUL. Do not mutate, retain, release or rely on termination. |
| `str!str` return | `ThornResult`: `ok` selects success vs error, `data` and `len` give UTF-8 bytes, `release` is the producing library's cleanup function. |
| `[u8]` input | `ThornU8View`: borrowed, contiguous `const uint8_t *data` and `size_t len` in bytes, no UTF-8 requirement. |
| `[u8]!str` return | `ThornU8Result`: copied byte values on success, UTF-8 error on failure. Same lifetime and release rules as `[f32]!str`. |
| `[f32]` input | `ThornF32View`: borrowed, contiguous `const float *data`, `size_t len` in elements. Read only for the duration of the call. An empty view may use `NULL`. |
| `[f32]!str` return | `ThornF32Result`: if `ok`, `values` holds a view copied into a new Thorn list. Otherwise `error` holds UTF-8. See ownership below. |

For a buffer result, initialize **both** views. Use `{NULL, 0}` for unused
storage, or keep a producer-owned cleanup pointer in `values.data`. A
non-null `release` is called once with **`values.data`**, including on
error, empty or malformed output. Keep error text live through that call;
a producer with separate cleanup must arrange it itself. A nonempty null
buffer, a list allocation larger than `PTRDIFF_MAX` bytes (header included),
an unrepresentable length or invalid error UTF-8 becomes an error. C
must still provide valid, aligned storage of the declared length and honor
borrowed-input lifetimes. See [the OpenCL and CPU example](../examples/heat_grid).
The bridge is for native projects, not WebAssembly or `no_alloc` kernels.

For `str!str` success and failure, Thorn validates and copies the bytes before
calling a non-null `release(data)` once. Empty results may use `NULL,0`.
Invalid UTF-8 becomes a recoverable error and still invokes cleanup. A null
release callback means no ownership transfer: the storage must survive until
copied, for example static bytes or the caller's borrowed view. Never return
stack storage. The allocator that produced an owned result must supply its
matching release function. Crossing into C is an explicit trust boundary, not
a sandbox. The initial ABI has no pointer escape, C callbacks into Thorn,
variadic calls or automatic external library discovery. Adapt existing libraries
in the C file with explicit declarations and your local C toolchain.

## Editors

Configure a stdio language server for `.th` files with command `thorn lsp`.
Use `thorn lsp --v1` to enable v1 for standalone files too. No socket or daemon
is started. [LSP 3.17](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/)
capabilities: full-document sync (open, change, save, close), pushed diagnostics,
document symbols and formatting. Positions are zero-based UTF-16 units as
required by the editor, distinct from CLI diagnostic columns. Open project
source buffers override matching files in memory; the server never writes a
formatting result or executes the application. It reads the manifest, locked
dependency snapshots and C declarations from disk. Save new files before relying
on imports. Local file URIs only; max frame body 8 MiB. No completions, debugger,
cross-project rename or incremental change protocol is advertised.
