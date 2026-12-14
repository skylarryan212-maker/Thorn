"""Serve an installed Relay web bundle and an optional disposable Paddock preview."""
import argparse
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ASSETS = {"/": ("index.html", "text/html"), "/relay.css": ("relay.css", "text/css"),
          "/relay.wasm": ("relay.wasm", "application/wasm")}
for name in ("relay.js", "worker.js", "bindings.js", "thorn.mjs"):
    ASSETS["/" + name] = name, "text/javascript"


def latest(port):
    # Explicit test-only loopback: no credentials, request forwarding, arbitrary
    # paths, actor selection or writes. This is not a production TLS proxy.
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    try:
        conn.request("GET", "/v2/latest", headers={"X-Paddock": "observer"})
        response = conn.getresponse()
        if response.status != 200 or response.getheader("Content-Type", "").split(";")[0] != "application/json":
            raise ValueError("Paddock unavailable")
        data = response.read(257)
        if len(data) > 256 or response.length not in (0, None):
            raise ValueError("Expected one small Paddock response")
        return data
    finally:
        conn.close()


class Handler(BaseHTTPRequestHandler):
    # A switch to offline may abort a poll after Paddock has already replied.
    def handle(self):
        try:
            super().handle()
        except ConnectionError:
            pass

    def log_message(self, *_):
        pass

    def do_GET(self):
        if self.headers.get("Host") != f"127.0.0.1:{self.server.server_port}":
            return self.send_error(400)
        if self.path == "/v2/latest":
            if not self.server.trial_port:
                return self.send_error(503)
            try:
                data = latest(self.server.trial_port)
            except (OSError, ValueError, http.client.HTTPException):
                return self.send_error(503)
            mime = "application/json"
        elif self.path in ASSETS:
            name, mime = ASSETS[self.path]
            try:
                data = (self.server.directory / name).read_bytes()
            except OSError:
                return self.send_error(404)
        else:
            return self.send_error(404)
        self.send_response(200)
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def serve(port, trial_port):
    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    server.directory = Path(__file__).resolve().parent
    server.trial_port = trial_port
    return server


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8018)
    parser.add_argument("--trial-port", type=int,
                        help="Paddock trial-loopback port; isolated host and disposable data only")
    args = parser.parse_args()
    if not 1 <= args.port <= 65535 or args.trial_port is not None and not 1 <= args.trial_port <= 65535:
        parser.error("use ports from 1 to 65535")
    if args.trial_port == args.port:
        parser.error("the dashboard and the Paddock trial need separate ports")
    with serve(args.port, args.trial_port) as httpd:
        print(f"Open http://127.0.0.1:{httpd.server_port}/ · Ctrl+C to stop", flush=True)
        try:
            httpd.serve_forever()
        except KeyboardInterrupt:
            pass
