# Paddock: a multi-user telemetry service

**Linux x86-64 implementation preview.** One host, one Thorn process, one SQLite database and a same-user Nginx sidecar on 127.0.0.1. No public endpoint. The [Phase 17 report](https://github.com/skylarryan212-maker/Thorn/blob/main/docs/decisions/phase-17.md) distinguishes implementation, automated rehearsal and the **outstanding independent human trial** [#114](https://github.com/skylarryan212-maker/Thorn/issues/114).

Four identities illustrate permissions. Red and blue can write and read **their own** laps. Observer can read red but cannot write. Ops can see aggregate service health and metrics, never telemetry. A lap is the key within one team. A retry with identical values does not duplicate it; later successful writes replace earlier values.

| Request | Example / meaning |
| --- | --- |
| GET /health | All mapped identities. Process responds with the API level. |
| GET /ready | Ops only. Can open the existing database and prepare a schema query. Not a guarantee that a subsequent write will commit. |
| GET /metrics | Ops only. Active workers, queue, high-water marks, outcomes, status counters and lines consumed. |
| POST /v1/laps | Writer only. One or more LF-terminated lines: `1,71425\n2,73500\n`. Returns `{"stored":2}`. |
| GET /v1/best | Lowest time, then lowest lap. Empty object before first write. |
| GET /v2/latest | Level 2 only. Highest lap number (not upload order). |

The wire format is canonical ASCII decimal, no spaces, signs, leading zeroes or CR. Lap 1–1,000,000,000, time 10,000–1,200,000 milliseconds. Bodies need Content-Length, at most 8 MiB. Each batch is one transaction. A bad or incomplete row rolls it back. A missing database or busy writer can yield 503. If the reply is lost around commit, check the result or retry the **same** batch. There is no exactly-once delivery guarantee.

## Independent operator trial

Use a fresh, unprivileged Linux account or disposable VM that supports filesystem Unix sockets, with **no unrelated processes under that account**. Need Python 3.12+, thread-safe system SQLite 3.24+ (`libsqlite3.so.0`), Nginx with HTTP SSL, OpenSSL 3, curl and GNU sha256sum. To produce your own kit, also use Rust 1.92.0 and GCC as in CI. Do not use personal keys or real telemetry. Pick an unused high port. Do not use sudo. Use one bash session, and keep the shell open between commands.

### Build and check the kit

From a clean repository root:

```sh
set -eu
umask 077
TRIAL=$(mktemp -d /tmp/paddock.XXXXXXXX)
KIT=$TRIAL/kit
RUN=$TRIAL/run
PKI=$TRIAL/identities
PORT=18443
cargo build --locked
THORN_CC=gcc python3 examples/paddock/tools/package.py --thorn target/debug/thorn --out "$KIT"
(cd "$KIT" && sha256sum -c SHA256SUMS)
```

The two binaries have distinct compiled API levels, not a switch on a running server. They are adjacent **local candidates**, not historical public releases. The kit includes both, the proxy template, deployment helper and these instructions. The manifest detects accidental changes, not publisher identity. On another machine use the same architecture, compatible Linux libraries, and an independently trusted artifact. Use fresh private paths and recheck the manifest after copying. The kit has no keys or database.

### Start level 1

```sh
mkdir -m 700 "$RUN"
python3 "$KIT/deploy.py" trial-pki "$PKI"
python3 "$KIT/deploy.py" configure "$RUN" "$PKI" "$PORT"
cd "$RUN"
"$KIT/paddock-v1" init
start() {
    "$KIT/paddock-v$1" serve >>service.log 2>&1 &
    APP=$!
    for _ in {1..100}; do
        if [ -S thorn-http.sock ]; then return; fi
        sleep .05
    done
    cat service.log >&2
    return 1
}
stop() {
    kill -TERM "$APP"
    wait "$APP"
    test ! -e thorn-http.sock
}
api() {
    local who=$1 path=$2
    shift 2
    curl --silent --show-error --max-time 10 --noproxy '*' \
      --cacert "$PKI/servers.crt" --cert "$PKI/$who.crt" --key "$PKI/$who.key" \
      -w '  HTTP %{http_code}\n' "https://127.0.0.1:$PORT$path" "$@"
}
start 1
nginx -e stderr -p "$RUN/" -c nginx.conf -t
nginx -e stderr -p "$RUN/" -c nginx.conf >proxy.log 2>&1 &
PROXY=$!
sleep 1
api ops /health
api ops /ready
api red /v1/laps --data-binary $'1,72400\n'
api blue /v1/best
api observer /v1/laps --data-binary $'1,54000\n'
api red /v2/latest
```

Expect API 1, ready, one stored row, blue empty, observer 403, latest 404. Stop on a mismatch. Keep the proxy running; the next steps deliberately include a brief interruption. Don't send traffic during the switch. No auto-retry at the proxy.

### Upgrade and roll back

```sh
stop
cp paddock.db paddock.before-upgrade.db
start 2
api ops /health
api red /v1/best
api red /v1/laps --data-binary $'2,71425\n'
api blue /v1/laps --data-binary $'1,70100\n'
api observer /v2/latest
api ops /metrics
stop
start 1
api ops /health
api red /v2/latest
api red /v1/best
api blue /v1/best
stop
kill -TERM "$PROXY"
wait "$PROXY"
tail service.log
```

Expect API 2 and the old 72,400 ms lap. Observer now sees lap 2 at 71,425 ms. After rollback, API 1 and latest 404 return. **The new writes remain:** red's best is 71,425 ms, blue's is 70,100 ms. Neither upgrade nor rollback changes schema 1. Do not run init twice or restore an old database as a routine rollback. The example takes its backup only after draining all connections to the database. For a live database use SQLite's backup API, not a standalone copy of an active WAL database.

If interrupted, inspect service.log and proxy.log. Drain the application and then the proxy using only the recorded live child PIDs for this trial. A stale socket is deliberately never removed on startup: confirm the old process has exited and use a new private run directory. Restore a stopped, consistent copy of the database there if needed. Inspect the trial files, then discard the disposable VM or just this trial directory including test keys. The throwaway certificates expire after one day.

**Report in [#114](https://github.com/skylarryan212-maker/Thorn/issues/114):** exact revision, architecture and versions, whether these steps worked without hand-holding, observed health/role/upgrade/rollback results, and any unexpected step or workaround. Do not attach identities, private keys, database contents or raw local paths. An AI running verify.py does **not** count as this independent trial.

## Trust and operating limits

- Nginx verifies client certificates against a dedicated external issuer and maps exact client subjects to a small allowlist. It discards incoming headers before setting the actor and forwarding a fixed-length request. Only trust a dedicated issuer with unique controlled subjects. The trial PKI is for offline rehearsal, not an account system, key-rotation or revocation service. See [Nginx TLS](https://nginx.org/en/docs/http/ngx_http_ssl_module.html#ssl_verify_client) and [proxy forwarding](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_pass_request_headers).
- The backend trusts its directory and caller. The socket lives inside an owned mode-0700 working directory. A same-account program can reach the backend or read the database; it is **inside** that boundary. The operator must isolate the account, keys and state. This is not tenant isolation against a privileged host operator.
- `serve` **never** falls back to TCP. The separate `trial-loopback` mode exists only for disposable isolated environments without Unix sockets. Any local process in its network namespace can supply an actor. Never use that mode with real data, on a shared host or in place of a trusted proxy. No remote access is configured.
- Default `serve 4 16 5000`: four workers, sixteen queued sockets, five seconds from admission. A busy service can shed with 503, time out with 504 or leave the client without a reply. Nginx has its own limits. A slow uploader can hold the one SQLite writer; clients must handle busy responses. There are no per-team quotas or fair scheduling guarantees. WAL, bounded SQL values and deadlines are not a hard disk, CPU or system memory limit.
- SIGTERM stops admissions and drains current work. A second delivered signal requests cooperative cancellation. Network waits poll for cancellation. An in-flight SQLite call or an already committed write cannot be revoked. A checked trap is still process-fatal. Monitor 5xx responses, expiry, queue depth, free disk, and response latency independently. This is not a public, highly available deployment or a zero-downtime upgrade.

## Automated rehearsal (from the repository root)

```sh
python3 examples/paddock/tools/verify.py --thorn target/debug/thorn --tls --bulk
python3 examples/paddock/tools/compare.py --kit "$KIT" --pairs 4 --cycles 1200
```

The first command includes ordinary service/lifecycle and TLS checks. `--bulk` includes the optional large-body memory replay. Without `--tls` it needs no proxy or test certificates. The second uses the same proxy for both services, four clients and a separately compiled standard-library Rust comparison (GNU linker and system SQLite). Both default to private Unix sockets. Only on a **dedicated** test host, `--trial-loopback` selects the disposable TCP fixture.
