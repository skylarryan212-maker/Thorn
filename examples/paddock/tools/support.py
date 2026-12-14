"""Shared process plumbing. All paths and identities are test-owned."""
import contextlib
import http.client
import json
import socket
import ssl
import subprocess
import time

from deploy import configure, issue, SOCKET


def trial_port(run):
    marker = run / "test-loopback-port"
    return int(marker.read_text()) if marker.exists() else None


def until(predicate, limit=3):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        if predicate():
            return
        time.sleep(.01)
    raise TimeoutError("expected state never arrived")


def finish(child):
    if child.poll() is None:
        child.terminate()
    try:
        out, err = child.communicate(timeout=12)
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()
        raise
    if child.returncode or err:
        raise RuntimeError((child.returncode, out, err))
    return out


@contextlib.contextmanager
def service(binary, run, workers=4, queue=16, timeout=5000):
    if (run / SOCKET).exists():
        raise FileExistsError(run / SOCKET)
    port = trial_port(run)
    args = [binary, "trial-loopback" if port else "serve", str(workers), str(queue), str(timeout)]
    if port:
        args.append(str(port))
    child = subprocess.Popen(args,
                             cwd=run, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        if port:
            import select
            assert select.select([child.stdout], [], [], 5)[0], "listener readiness timeout"
            assert child.stdout.readline().strip() == str(port)
        else:
            until(lambda: (run / SOCKET).exists() or child.poll() is not None)
        if child.poll() is not None:
            raise RuntimeError("service exited before readiness")
        yield child
    finally:
        if child.stdout and not child.stdout.closed:
            finish(child)
        assert not (run / SOCKET).exists(), "listener left on disk after drain"


def init(binary, run):
    run.mkdir(mode=0o700)
    if (run.parent / "isolated-loopback-test").exists():
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            (run / "test-loopback-port").write_text(str(sock.getsockname()[1]))
    subprocess.run([binary, "init"], cwd=run, check=True, timeout=10)


def send(run, head):
    port = trial_port(run)
    if port:
        sock = socket.create_connection(("127.0.0.1", port), timeout=12)
    else:
        sock = socket.socket(socket.AF_UNIX)
        sock.settimeout(12)
        sock.connect(str(run / SOCKET))
    sock.sendall(head)
    return sock


def receive(sock):
    with sock:
        response = http.client.HTTPResponse(sock)
        response.begin()
        data = response.read()
        return response.status, json.loads(data) if data else None


def request(run, actor, path, body=None):
    method = "GET" if body is None else "POST"
    data = body or b""
    header = (f"{method} {path} HTTP/1.1\r\nX-Paddock: {actor}\r\n"
              f"Content-Length: {len(data)}\r\n\r\n")
    return receive(send(run, header.encode() + data))


def context(pki, actor):
    ctx = ssl.create_default_context(cafile=str(pki / "servers.crt"))
    if actor:
        ctx.load_cert_chain(pki / (actor + ".crt"), pki / (actor + ".key"))
    return ctx


def call(conn, path, body=None, headers=None):
    conn.request("GET" if body is None else "POST", path, body, headers or {})
    resp = conn.getresponse()
    return resp.status, resp.read()


@contextlib.contextmanager
def proxy(run, pki):
    if not pki.exists():
        issue(pki)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    configure(run, pki, port, trial_port=trial_port(run))
    with (run / "proxy.log").open("wb") as log:
        child = subprocess.Popen(["nginx", "-e", "stderr", "-p", str(run) + "/", "-c", "nginx.conf"],
                                 cwd=run, stderr=log)
        try:
            def start():
                if child.poll() is not None:
                    raise RuntimeError((run / "proxy.log").read_text())
                with socket.socket() as probe:
                    return probe.connect_ex(("127.0.0.1", port)) == 0
            until(start)
            yield port
        finally:
            if child.poll() is None:
                child.terminate()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
                raise
            if child.returncode:
                raise RuntimeError((run / "proxy.log").read_text())


def connect(port, ctx):
    return http.client.HTTPSConnection("127.0.0.1", port, context=ctx, timeout=12)
