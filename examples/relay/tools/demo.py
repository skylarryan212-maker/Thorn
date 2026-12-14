"""Run a disposable Paddock v2 demo and Relay on an isolated Linux test host."""
import argparse
import contextlib
from pathlib import Path
import runpy
import sys
import tempfile
import threading

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "paddock/tools"))
import support


def demo(binary, web, port):
    with tempfile.TemporaryDirectory(prefix="relay-demo-") as tmp, contextlib.ExitStack() as stack:
        folder = Path(tmp)
        (folder / "isolated-loopback-test").touch()
        run = folder / "state"
        support.init(binary, run)
        stack.enter_context(support.service(binary, run))
        server = stack.enter_context(runpy.run_path(str(web / "serve.py"))["serve"](port, support.trial_port(run)))
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        stack.callback(server.shutdown)
        print(f"Open http://127.0.0.1:{server.server_port}/ and choose Connect live.")
        for line in (web / "stint.csv").read_text().splitlines()[1:]:
            input(f"Enter to send {line}, Ctrl+C to stop: ")
            status, response = support.request(run, "red", "/v1/laps", (line + "\n").encode())
            if status != 200 or response != {"stored": 1}:
                raise RuntimeError("Paddock did not accept the example lap")
        input("Last lap sent. Enter to shut down: ")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web", required=True, type=Path)
    parser.add_argument("--paddock", required=True, type=Path)
    parser.add_argument("--port", type=int, default=8018)
    args = parser.parse_args()
    try:
        demo(args.paddock.resolve(), args.web.resolve(), args.port)
    except (EOFError, KeyboardInterrupt):
        pass
