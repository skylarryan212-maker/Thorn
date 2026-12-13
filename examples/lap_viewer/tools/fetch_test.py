"""Optional loopback integration for HTTPS transport: no public server or repo changes."""
import functools
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import ssl
import subprocess
import tempfile
import threading


def test(tmp):
    project = tmp / "viewer"
    root = Path(__file__).resolve().parents[1]
    shutil.copytree(root, project, ignore=shutil.ignore_patterns("target", "__pycache__"))
    vendor = project / "vendor/pace-1-0-0"
    subprocess.run(["thorn", "pack"], cwd=vendor, check=True)
    public = tmp / "files"
    public.mkdir()
    shutil.copy(vendor / "target/pace-1.0.0.thpkg", public)
    shutil.rmtree(vendor)
    lock = (project / "thorn.lock").read_bytes()
    pin = lock.decode().split()[-1]
    key, cert = tmp / "server.key", tmp / "server.crt"
    subprocess.run(["openssl", "req", "-new", "-newkey", "rsa:2048", "-x509", "-nodes",
                    "-days", "1", "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1",
                    "-keyout", str(key), "-out", str(cert)], check=True, stderr=subprocess.DEVNULL)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    handler = functools.partial(SimpleHTTPRequestHandler, directory=public)
    env = dict(os.environ, CURL_CA_BUNDLE=str(cert), NO_PROXY="127.0.0.1")
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        server.socket = context.wrap_socket(server.socket, server_side=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            url = f"https://127.0.0.1:{server.server_port}/pace-1.0.0.thpkg"
            cmd = ["thorn", "fetch", "pace@1.0.0", url]
            assert subprocess.run([*cmd, "0" * 64], cwd=project, env=env).returncode != 0
            assert not vendor.exists()
            subprocess.run([*cmd, pin], cwd=project, env=env, check=True)
        finally:
            server.shutdown()
    assert (project / "thorn.lock").read_bytes() == lock
    subprocess.run(["thorn", "deps"], cwd=project, check=True)
    subprocess.run(["thorn", "test"], cwd=project, check=True)
    subprocess.run(["thorn", "build"], cwd=project, check=True)
    subprocess.run(["thorn", "build", "--web"], cwd=project, check=True)
    print("HTTPS restore and offline builds passed; unchanged lock")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        test(Path(folder))
