# Structured tasks and concurrent HTTP

Supported deployment for this phase: Linux x86-64, one trusted application process,
one loopback listener and an existing TLS reverse proxy on the same host. The
[example](../examples/pitwall_pool) includes an nginx block and a verified client
smoke test. Windows and macOS have native code paths and CI jobs, not a measured
deployment claim. Ordinary programs stay sequential. No new CLI flag is needed.

## Independent work

In a v1 project:

```
use std.tasks
normalize(s:str):str!str=
 ms=int(s)?
 if ms<=0:return Err("bad lap")
 str(ms)
rows=["71425","72610","72593"]
print(tasks.map(rows,2,4,500,normalize)?)
```

* `tasks.map(inputs,workers,queue,timeout_ms,work):[str]!str` starts a fixed
  pool for one call, feeds a bounded FIFO, joins every worker, then returns the
  results **in input order**. The owner blocks when the queue is full. Use
  1–64 workers, 1–4,096 waiting messages, and a 0–86,400,000 ms relative
  timeout for the entire scope (zero disables this deadline). Worker numbers
  and completion order are not deterministic. The input and output lists and
  their indexing storage are proportional to batch size, not queue capacity.
* `work` is an exact named function or lambda taking a `str` and returning
  `str` or `str!str`. Text is copied by byte length including embedded NULs.
  Local mutation stays local. Captures may be scalars or aggregates containing
  no reference-counted values. No captured strings, lists, maps, sets, enums
  or dynamic function values. Send JSON for a structured message; do not
  capture a mutable list. Checked helpers and local `&` calls remain usable.
* The checker follows resolved calls and callbacks. It rejects direct global
  access, dynamic invocation, native and OS calls, process I/O, arguments,
  explicit exit/panic, list unpacking with an implicit panic, or a nested pool.
  Use `tasks.wait`, not `std.time.sleep_ms`. A top-level variable read by
  a named worker is a global, even if assigned just once. An eligible scalar
  captured by a lambda is instead copied when the lambda is made.
* The first recorded worker `Err` requests sibling cancellation. Already
  completed successes are discarded and the error returns after join.
  Simultaneous errors race; do not rely on the lowest index winning.
  Deadlines and `tasks.cancel()` also return `Err`. Error values are the
  recoverable path. Checked runtime traps such as an unchecked invalid
  index still **end the process** with status 101, not just that request.
  Use `?`/`??` or explicit validation for input errors.

## Typed numeric batches

`tasks.map_f32(chunks,workers,queue,timeout_ms,work):[[f32]]!str` sends
one contiguous `[f32]` per invocation of an exact `[f32] -> [f32]` or
`[f32] -> [f32]!str` worker. No conversion through text or JSON, no shared
Thorn lists, no native calls inside a worker. Each input is copied into the
worker; each successful result is copied back to the owner. Workers can
return a different length from their input, including zero. Scalar
captures, queue and deadline bounds, cooperative cancellation, discard on
failure, and input-order results are the same as for text. A scope creates
and joins its pool on each call. Amortize that and the copies with
substantial chunks; queue capacity does not bound total input/result storage.

For a deterministic reduction, compute per-chunk summaries (e.g. an
output of one value each), then fold those in input order on the owner.
Floating-point rounding can differ if you change chunk boundaries or the
sum order. The [thermal trays example](../examples/heat_grid#phase-21-batched-thermal-trays)
keeps binary32 steps and one explicit binary64 reduction order, and compares
all cells against its serial path. It also shows explicitly reserved OpenCL
buffers with synchronous transfer and a CPU fallback, not worker-driven
automatic GPU execution.

## Control inside a worker

| Function | Meaning |
| --- | --- |
| `tasks.worker()` | One-based worker number; zero on the owner thread. |
| `tasks.cancelled()` | True if this scope was cancelled or this task's deadline has elapsed. |
| `tasks.wait(ms)` | Cancellation-aware pause. Returns false if cancelled, invalid (outside 0–86,400,000 ms), the clock fails, or called outside a worker. |
| `tasks.drain()` | Stop new HTTP admissions but finish accepted requests. True only in a server worker. |
| `tasks.cancel()` | Cancel this entire map or server, including queued work. True only in a worker. |

Cancellation is cooperative. A loop doing substantial computation should poll
`tasks.cancelled()` and return promptly. Waiting and network code recheck
cancellation; no thread is forcibly stopped inside an allocator or while
owning a value. A callback that loops forever without checking can prevent
a join forever. Use an external process supervisor for a hard stop. Control
functions other than `worker` return false outside workers. Do not expose
drain or cancellation as an unauthenticated web endpoint.

## Serving requests

```
use std.http
route(r:http.Request)=http.Response(200,"text/plain",r.target)
print(http.listen(0)?)
print(http.serve(100,4,16,2000,route)?)
```

`http.serve(limit,workers,queue,timeout_ms,handler):str!str` takes over an
idle `http.listen` listener. It closes it on return, even on bad settings.
It cannot take an absent or already busy listener. No handler sees a socket
or other client's request. Handlers have the same `Request -> Response`
shape as `serve_one` but are exact functions subject to worker checks.

* `limit` is a **connection count**, including malformed and rejected work.
  A positive limit closes admission at that count. Zero runs until shutdown.
  Use the same worker and queue bounds as `map` and **1–86,400,000 ms**
  per connection from acceptance, including queue time, reading and writing.
* An accepted socket either enters the FIFO or is rejected immediately with
  a best-effort **503**. The OS listen backlog is separate. Deadlines produce
  **504** before a response begins; if a write has started it is never retried.
  A cancelled scope responds **503** where possible. Invalid framing or
  UTF-8 produces **400**, an invalid application response **500**.
  Disconnects and partial writes may leave the client without a response.
* On POSIX the first SIGTERM/SIGINT requests drain. A second delivered
  signal requests cancellation, including during drain. Signals can coalesce.
  The handlers are scoped to the serving call; do not combine them with
  another signal owner. Windows uses the count limit or worker controls
  rather than taking over the application's console.
* On success `serve` returns a line of `name=value` counters. `accepted`
  equals `completed + rejected + expired + cancelled + invalid + failed`.
  `completed` counts successful response writes including application 4xx;
  `invalid` covers wire framing or text decoding, `failed` includes bad
  responses or failed writes. `peak_active` includes socket reads;
  `peak_queue` counts waiting sockets only. A listener or worker startup
  failure returns `Err` with a reason.

This deliberately reuses the [simple HTTP subset](../examples/pitwall#http-scope):
UTF-8, fixed lengths, 16 KiB headers, 1 MiB bodies, one request per connection.
It does not offer end-to-end encryption, durable work queues, exactly-once
delivery, rate limiting, authentication or per-request memory isolation.
See [design and measurements](decisions/phase-7.md).

## Request streams

The [Paddock candidate](../examples/paddock) uses the same worker pool,
FIFO, signal handling, deadline, response limit and cooperative cancellation,
but permits a request to be consumed before the upload completes:

```
use std.http
route(r:http.Request):http.Response=
 match http.body_line():
  Err(_):http.Response(400,"text/plain","bad line")
  Ok(line):http.Response(200,"text/plain",line)
http.listen_private()?
print(http.serve_stream(0,4,16,5000,route)?)
```

* `http.listen_private():()!str` binds `thorn-http.sock` in a Linux
  working directory owned by the effective user and mode 0700. It
  refuses to replace an existing entry; stop removes the listener.
  This is a same-account trust boundary, **not** client authentication.
  Only the configured proxy should supply actor headers. Ordinary
  `listen` binds TCP loopback: other local processes can reach it.
* `http.serve_stream(limit,workers,queue,timeout_ms,handler):str!str`
  takes over an idle listener. The request has an empty `body`; headers
  are available immediately. The stream accepts at most 8 MiB by
  Content-Length. Missing length means no body. No transfer encodings.
  The response still uses the ordinary bounded UTF-8 wire format.
* `http.body_line():str!str` reads at most 4,096 **bytes** through
  and including LF; empty means declared end. Missing final LF,
  invalid UTF-8, disconnect before the expected bytes, cancellation and
  oversize lines are errors. Return on error, do not treat it as EOF.
  Read through EOF before committing a batch. Reading doesn't reserve
  a whole body: a 16 KiB receive window plus one line per active reader.
* `http.stats():str!str` snapshots JSON **inside** a streaming handler.
  Counters above plus `active`, `queued`, `lines`, `status_4xx` and
  `status_5xx`. Accepted work includes the sampler itself. Lines count
  LF-delimited items pulled, including input later rejected. Application
  status counters count written responses, not overload/deadline replies.
  Neither method exposes another connection's data. On the owner these
  functions return an error; ordinary worker scopes cannot call them.
* Only this scope permits `std.sqlite` host calls. Handles are thread-
  and request-local. The application must finalize and close each handle.
  Leftovers are finalized and closed at callback return, rolling back
  unfinished transactions and failing the reply. This **does not** reverse
  a completed commit. The compiler checks shared helpers separately for
  different worker kinds. No other native, filesystem or arbitrary network
  effects are authorized. SQLite operations may block; check cancellation
  during long jobs and bound both lock waits and query work.
* Use a system [SQLite build with threading support](https://www.sqlite.org/threadsafe.html).
  The owner loads the dynamic API before starting workers and rejects a
  build compiled without mutex support. Keep the system threading mode;
  do not reconfigure SQLite from another host library.
  [Qualification and remaining limits](decisions/phase-17.md).
