"""Disposable deployment checks; not the independent operator's trial."""
import argparse
import contextlib
import json
import os
from pathlib import Path
import select
import signal
import sqlite3
import subprocess
import tempfile

from package import build
from support import (SOCKET, call, connect, context, finish, init, proxy, receive,
                     request, send, service, until)

BEST = "/v1/best"
LAPS = "/v1/laps"
LATEST = "/v2/latest"
HEALTH = b"GET /health HTTP/1.1\r\nX-Paddock: red\r\n\r\n"
HEAD = b"POST /v1/laps HTTP/1.1\r\nX-Paddock: red\r\nContent-Length: 16\r\n\r\n"


def stats(run):
    status, metrics = request(run, "ops", "/metrics")
    assert status == 200
    assert metrics["accepted"] == sum(metrics[k] for k in (
        "active", "queued", "completed", "invalid", "rejected", "expired", "failed", "cancelled"))
    return metrics


@contextlib.contextmanager
def hold_writer(run):
    """Do not count a connection as active just because connect returned."""
    with send(run, HEAD + b"1,71425\n") as first, contextlib.closing(
            sqlite3.connect(run / "paddock.db", timeout=0)) as probe:
        def reserved():
            try:
                probe.execute("BEGIN IMMEDIATE")
            except sqlite3.OperationalError as error:
                if error.sqlite_errorcode & 255 != sqlite3.SQLITE_BUSY:
                    raise
                return True
            probe.rollback()
            return False
        until(reserved)
        yield first


def lifecycle(binary, run):
    init(binary, run)
    run.chmod(0o755)
    p = subprocess.run([binary, "serve"], cwd=run, timeout=3, capture_output=True)
    assert p.returncode and b"0700" in p.stderr
    run.chmod(0o700)
    marker = run / SOCKET
    marker.write_text("occupied")
    p = subprocess.run([binary, "serve"], cwd=run, timeout=3, capture_output=True)
    assert p.returncode and marker.read_text() == "occupied"
    marker.unlink()
    db = run / "paddock.db"

    with service(binary, run, 3, 3, 2500):
        assert request(run, "unassigned", BEST)[0] == 403
        assert request(run, "red", "/metrics")[0] == 403
        assert request(run, "red", "/ready")[0] == 403
        assert request(run, "ops", "/ready") == (200, {"ready": True})
        assert request(run, "ops", BEST)[0] == 403
        assert request(run, "observer", LAPS, b"1,20000\n")[0] == 403
        with send(run, HEAD + b"1,71425\n") as partial:
            # The callback must have actually consumed one line before
            # the rest exists. A full-body buffering implementation fails.
            until(lambda: stats(run)["lines"] == 1)
            assert request(run, "red", BEST) == (200, {})
            partial.sendall(b"2,72000\n")
            assert receive(partial) == (200, {"stored": 2})
        assert request(run, "blue", BEST) == (200, {})
        assert request(run, "blue", LAPS, b"1,64000\n") == (200, {"stored": 1})
        assert request(run, "blue", BEST) == (200, {"lap": 1, "ms": 64000})
        old = (200, {"lap": 1, "ms": 71425})
        assert request(run, "observer", BEST) == old
        for invalid in (b"bad\n", b"2,90000", b"\xff\n", b"x" * 4096 + b"\n"):
            assert request(run, "red", LAPS, b"1,54000\n" + invalid)[0] == 400
            assert request(run, "red", BEST) == old
        before = stats(run)["lines"]
        with send(run, HEAD + b"1,54000\n"):
            until(lambda: stats(run)["lines"] > before)
        until(lambda: stats(run)["active"] == 1)
        assert request(run, "red", BEST) == old
        with contextlib.closing(sqlite3.connect(db)) as other:
            other.execute("BEGIN IMMEDIATE")
            assert request(run, "red", LAPS, b"1,52000\n")[0] == 503
            other.rollback()
        db.rename(run / "away")
        assert request(run, "red", BEST)[0] == 503 and not db.exists()
        assert request(run, "ops", "/ready")[0] == 503
        (run / "away").rename(db)
        assert request(run, "ops", "/ready")[0] == 200
        assert request(run, "red", BEST) == old
        assert request(run, "red", LAPS, b"1,71425\n") == (200, {"stored": 1})
        assert stats(run)["status_5xx"] >= 2
    with service(binary, run, 2, 2, 350):
        assert receive(send(run, HEAD + b"1,54000\n"))[0] == 504
        assert request(run, "red", BEST) == old
        assert stats(run)["expired"] == 1
    with service(binary, run, 1, 2, 5000) as child:
        with hold_writer(run) as first:
            waiting = [send(run, HEALTH) for _ in range(6)]
            readable, _, _ = select.select(waiting, [], [], 2)
            assert readable, "no backpressure"
            assert receive(readable[0])[0] == 503
            waiting.remove(readable[0])
            first.sendall(b"2,72000\n")
            assert receive(first)[0] == 200
            results = [receive(s)[0] for s in waiting]
            assert 503 in results and 200 in results
        counters = stats(run)
        assert counters["peak_active"] == 1 and counters["peak_queue"] == 2
        with hold_writer(run) as first:
            waiting = [send(run, HEALTH) for _ in range(3)]
            readable, _, _ = select.select(waiting, [], [], 2)
            assert readable
            child.send_signal(signal.SIGTERM)
            first.sendall(b"2,72000\n")
            assert receive(first)[0] == 200
            assert sorted(receive(s)[0] for s in waiting) == [200, 200, 503]
            summary = finish(child)
            assert "peak_queue=2" in summary, summary
    with service(binary, run):
        assert request(run, "red", BEST) == old
        assert request(run, "blue", BEST) == (200, {"lap": 1, "ms": 64000})
    print("PASS: incremental reads, tenant/role checks, atomic failure, storage recovery,"
          " timeout, shedding, drain and restart")


def bulk(binary, run):
    """Expose the service's high-water mark, not the Python client's buffers."""
    init(binary, run)
    with service(binary, run, 1, 2, 30000) as child:
        total = 0
        for count in (128, 262144, 786432):
            rows = b"1,71425\n" * count
            assert request(run, "red", LAPS, rows) == (200, {"stored": count})
            assert request(run, "red", BEST) == (200, {"lap": 1, "ms": 71425})
            total += count
            assert stats(run)["lines"] == total
            memory = Path(f"/proc/{child.pid}/status").read_text().splitlines()
            peak = next(int(line.split()[1]) for line in memory if line.startswith("VmHWM:"))
            print("PASS bulk:", len(rows), "bytes;", count, "records;", peak, "peak backend KiB")


def ownership(thorn, root):
    """A worker never inherits an earlier request's handles or transaction."""
    project = root / "request-owner"
    project.mkdir(mode=0o700)
    (project / "src").mkdir()
    (project / "thorn.toml").write_text('[package]\nname="owner"\nedition="v1"\nversion="1.0.0"\n')
    (project / "src/main.th").write_text('''use std.http
use std.sqlite as sql
probe(path:str):str!str=
 db=sql.existing("paddock.db")?
 if path=="/abandon":
  sql.begin(db)?
  sql.exec(db,"INSERT INTO laps VALUES(1,2,70000)")?
  s=sql.prepare(db,"SELECT 1")?
  return str(s.id)
 n=sql.scalar(db,"SELECT count(*) FROM laps")?
 sql.close(db)?
 n
route(r:http.Request,status:int)=http.Response(status,"application/json",probe(r.target)??"null")
if args[0]=="serve":http.listen_private()?
else:print(http.listen(int(args[4])?)?)
status=200
print(http.serve_stream(0,1,2,2000,{r->route(r,status)})?)
''')
    subprocess.run([thorn, "build"], check=True, cwd=project, timeout=120)
    run = root / "private"
    with service(project / "target/owner", run, 1, 2):
        expected = request(run, "red", "/count")
        assert expected == (200, 3)
        for _ in range(40):  # exceeds every per-worker slot bound
            assert request(run, "red", "/abandon")[0] == 500
        assert request(run, "red", "/count") == expected
    print("PASS: 40 abandoned statement/transaction scopes released and rolled back")


def versions(kit, run, pki):
    earlier, current = kit / "paddock-v1", kit / "paddock-v2"
    init(earlier, run)
    with proxy(run, pki) as port:
        def fetch(actor, path, data=None, expected=200, headers=None):
            with contextlib.closing(connect(port, context(pki, actor))) as conn:
                status, body = call(conn, path, data, headers)
            assert status == expected, (status, body, actor, path)
            return json.loads(body) if status == 200 else None
        with service(earlier, run):
            assert fetch("ops", "/health") == {"api": 1}
            fetch("red", LATEST, expected=404)
            assert fetch("red", LAPS, b"1,72400\n") == {"stored": 1}
        with service(current, run):
            assert fetch("ops", "/health") == {"api": 2}
            fetch(None, BEST, expected=400)
            fetch("unassigned", BEST, expected=403)
            fetch("observer", LAPS, b"2,70000\n", expected=403)
            fetch("ops", BEST, expected=403)
            fetch("red", "/metrics", expected=403)
            assert fetch("red", BEST) == {"lap": 1, "ms": 72400}
            assert fetch("blue", BEST, headers={"X-Paddock": "red"}) == {}
            assert fetch("blue", LAPS, b"1,70200\n") == {"stored": 1}
            assert fetch("blue", BEST) == {"lap": 1, "ms": 70200}
            assert fetch("red", LAPS, b"2,71425\n") == {"stored": 1}
            assert fetch("observer", LATEST) == {"lap": 2, "ms": 71425}
            with contextlib.closing(connect(port, context(pki, "red"))) as slow:
                slow.request("POST", LAPS, b"1,50000\n", {"Content-Length": "16"})
                until(lambda: fetch("ops", "/metrics")["lines"] >= 3)
            until(lambda: fetch("ops", "/metrics")["active"] == 1)
            assert fetch("red", BEST) == {"lap": 2, "ms": 71425}
        with service(earlier, run):
            assert fetch("ops", "/health") == {"api": 1}
            fetch("red", LATEST, expected=404)
            assert fetch("red", BEST) == {"lap": 2, "ms": 71425}
            assert fetch("blue", BEST) == {"lap": 1, "ms": 70200}
    print("PASS: Nginx mTLS, two release candidates, partial upload, actor separation,"
          " upgrade, rollback and retained writes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--kit", type=Path)
    group.add_argument("--thorn", type=Path)
    parser.add_argument("--trial-loopback", action="store_true", help="isolated trusted host only")
    parser.add_argument("--bulk", action="store_true", help="large-body memory replay")
    parser.add_argument("--tls", action="store_true", help="requires nginx and openssl")
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("assertions are required")
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="paddock-", dir="/tmp") as tmp:
        root = Path(tmp)
        if args.trial_loopback:
            (root / "isolated-loopback-test").touch()
        if args.thorn:
            kit = root / "kit"
            build(args.thorn.resolve(), kit)
        else:
            kit = args.kit.resolve()
        subprocess.run(["sha256sum", "-c", "SHA256SUMS"], cwd=kit, check=True)
        lifecycle(kit / "paddock-v2", root / "private")
        if args.thorn:
            ownership(args.thorn.resolve(), root)
        if args.bulk:
            bulk(kit / "paddock-v2", root / "large")
        if args.tls:
            versions(kit, root / "release", root / "pki")
