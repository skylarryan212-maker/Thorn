"""Test two installed web previews on a single local origin with a disposable profile."""
import argparse
import contextlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import runpy
import sys
import tempfile
import threading

from playwright.sync_api import expect, sync_playwright


@contextlib.contextmanager
def running(server):
    with server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server
        finally:
            server.shutdown()
            thread.join(3)


class Fixture(BaseHTTPRequestHandler):
    """Controlled responses for bad input and stale-response tests, not Paddock."""
    def log_message(self, *_):
        pass

    def do_GET(self):
        assert self.path == "/v2/latest" and self.headers["X-Paddock"] == "observer"
        body = self.server.body
        if body is None:
            return self.send_error(503)
        if self.server.wait:
            self.server.arrived.set()
            self.server.release.wait(4)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        with contextlib.suppress(OSError):
            self.wfile.write(body)


def desktop_width(page):
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")


def check(browser, previous, current):
    page = browser.new_page(viewport={"width": 1080, "height": 900})
    exceptions = []
    page.on("pageerror", lambda exc: exceptions.append(str(exc)))

    def saved():
        return page.evaluate("localStorage.getItem('thorn.relay.recording')")

    def load(data):
        page.locator("#file").set_input_files({"name": "stint.csv", "mimeType": "text/csv", "buffer": data})

    with running(ThreadingHTTPServer(("127.0.0.1", 0), Fixture)) as source:
        source.wait, source.body = False, None
        source.arrived, source.release = threading.Event(), threading.Event()
        # Same origin across the upgrade, without carrying cookies or files
        # from the developer's browser. The shipped loopback handler is used.
        with running(runpy.run_path(str(previous / "serve.py"))["serve"](0, source.server_port)) as server:
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            expect(page.locator("#best")).to_have_text("1:11.425")
            expect(page.locator("#span")).not_to_be_editable()
            desktop_width(page)
            page.keyboard.press("Tab")
            expect(page.locator("#open")).to_be_focused()
            with page.expect_file_chooser() as choose:
                page.keyboard.press("Enter")
            choose.value.set_files(previous / "stint.csv")
            expect(page.locator("#total")).to_have_text("12")
            page.keyboard.press("Tab")
            expect(page.locator("#toggle")).to_be_focused()
            page.keyboard.press("Tab")
            expect(page.locator("#target")).to_be_focused()
            page.keyboard.press("Control+a")
            page.keyboard.type("71300")
            page.keyboard.press("Enter")
            expect(page.locator("#goal")).to_have_text("71300")
            first = saved()
            assert json.loads(first)["version"] == 1
            server.directory = current
            page.reload()
            expect(page.locator("#target")).to_have_value("71300")
            expect(page.locator("#span")).to_have_value("5")
            expect(page.locator("#span")).to_be_editable()
            expect(page.locator("#total")).to_have_text("12")
            assert saved() == first
            page.locator("#span").fill("21")
            page.keyboard.press("Enter")
            expect(page.locator("#error")).to_contain_text("Average window")
            assert saved() == first
            page.locator("#span").fill("2")
            page.keyboard.press("Enter")
            expect(page.locator("#average")).to_have_text("1:11.047")
            snapshot = saved()
            assert json.loads(snapshot)["version"] == 2
            for data, message in ((b"\xff", "UTF-8"), (b"x" * 8193, "8 KiB"),
                                  (b"lap,ms\n1,123", "Time"), (b"lap,ms\n1,71425\n1,72000", "increase")):
                load(data)
                expect(page.locator("#error")).to_contain_text(message)
                assert saved() == snapshot
            page.set_viewport_size({"width": 360, "height": 840})
            page.reload()
            expect(page.locator("#average")).to_have_text("1:11.047")
            desktop_width(page)
            page.locator("#toggle").focus()
            page.keyboard.press("Space")
            expect(page.locator("#signal")).to_contain_text("Connection lost")
            expect(page.locator("#best")).to_have_text("1:10.995")
            source.body = b'{"lap":15,"ms":71555}'
            expect(page.locator("#latest")).to_have_text("1:11.555")
            expect(page.locator("#signal")).to_have_text("Live")
            # The worker is already loaded. A genuine network outage must
            # not destroy the live snapshot or block local settings.
            page.context.set_offline(True)
            expect(page.locator("#signal")).to_contain_text("Connection lost")
            expect(page.locator("#latest")).to_have_text("1:11.555")
            page.locator("#target").fill("71330")
            page.keyboard.press("Enter")
            expect(page.locator("#goal")).to_have_text("71330")
            snapshot = saved()
            assert "71555" not in snapshot
            source.body = b'{"lap":17,"ms":72000}'
            page.context.set_offline(False)
            expect(page.locator("#latest")).to_have_text("1:12.000")
            expect(page.locator("#total")).to_have_text("2")
            page.locator("#target").fill("71400")
            source.body = b'{"lap":17,"ms":72009}'
            expect(page.locator("#latest")).to_have_text("1:12.009")
            expect(page.locator("#target")).to_have_value("71400")
            expect(page.locator("#total")).to_have_text("2")
            source.body = b'{"lap":1,"ms":1}'
            expect(page.locator("#signal")).to_contain_text("Invalid response")
            expect(page.locator("#latest")).to_have_text("1:12.009")
            source.body = b"x" * 257
            expect(page.locator("#signal")).to_contain_text("Connection lost")
            source.wait = True
            source.body = b'{"lap":18,"ms":71444}'
            assert source.arrived.wait(5)
            page.locator("#toggle").press("Enter")
            expect(page.locator("#signal")).to_have_text("Offline")
            source.release.set()
            expect(page.locator("#latest")).to_have_text("1:11.100")
            expect(page.locator("#source")).to_have_text("Recording")
            assert saved() == snapshot
            page.evaluate("localStorage.setItem('thorn.relay.recording', 'newer')")
            page.locator("#settings button").click()
            expect(page.locator("#error")).to_contain_text("Another tab")
            page.reload()
            expect(page.locator("#readonly")).to_be_visible()
            expect(page.locator("#source")).to_have_text("Sample")
            page.locator("#settings button").click()
            expect(page.locator("#notice")).to_contain_text("Not saved")
            assert saved() == "newer" and not exceptions, exceptions
            page.close()
    print("Installed Chromium: worker, keyboard, 360/1080px, CSV, settings, save upgrade, outage and reconnect passed")


def ordered_actions(browser, current):
    page = browser.new_page()

    def delayed_import(data):
        page.locator("#file").set_input_files(
            {"name": "delayed.csv", "mimeType": "text/csv", "buffer": data})
        page.wait_for_function("typeof window.finishRecording === 'function'")

    with running(ThreadingHTTPServer(("127.0.0.1", 0), Fixture)) as source:
        source.wait, source.body = False, b'{"lap":9,"ms":73700}'
        with running(runpy.run_path(str(current / "serve.py"))["serve"](0, source.server_port)) as server:
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            expect(page.locator("#best")).to_have_text("1:11.425")
            # Only slow delivery of a real test file. The installed hosts,
            # worker and state engine still handle the actual load and poll.
            page.evaluate("""() => {
                const read = File.prototype.arrayBuffer;
                File.prototype.arrayBuffer = function () {
                    if (this.name !== 'delayed.csv') return read.call(this);
                    return new Promise(resolve => {
                        window.finishRecording = () => {
                            delete window.finishRecording;
                            resolve(read.call(this));
                        };
                    });
                };
            }""")
            toggle = page.locator("#toggle")
            delayed_import(b"lap,ms\n7,71222\n8,71000\n")
            expect(toggle).to_have_text("Connect live")
            toggle.press("Enter")
            page.evaluate("window.finishRecording()")
            expect(page.locator("#signal")).to_have_text("Live")
            expect(page.locator("#latest")).to_have_text("1:13.700")
            saved = page.evaluate("localStorage.getItem('thorn.relay.recording')")
            assert json.loads(saved)["csv"] == "lap,ms\n7,71222\n8,71000\n"

            delayed_import(b"lap,ms\n19,71800\n")
            expect(toggle).to_have_text("Back to offline")
            toggle.press("Enter")
            page.evaluate("window.finishRecording()")
            page.locator("#target").fill("71133")
            page.locator("#target").press("Enter")
            # A later edit is a barrier: an incorrectly reinterpreted toggle
            # would already have started a poll by the time the edit appears.
            expect(page.locator("#goal")).to_have_text("71133")
            expect(page.locator("#signal")).to_have_text("Offline")
            expect(page.locator("#latest")).to_have_text("1:11.800")
            expect(page.locator("#source")).to_have_text("Recording")
            page.close()
    print("Installed Chromium: a Connect or Stop during import keeps the requested action order")


def paddock(browser, current, binary):
    # Existing Phase 17 lifecycle with disposable data, not an operator trial.
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "paddock/tools"))
    import support
    with tempfile.TemporaryDirectory(prefix="relay-api-") as tmp:
        folder = Path(tmp)
        (folder / "isolated-loopback-test").touch()
        run = folder / "state"
        support.init(binary, run)
        with running(runpy.run_path(str(current / "serve.py"))["serve"](0, support.trial_port(run))) as server:
            page = browser.new_page()
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            with support.service(binary, run):
                page.locator("#toggle").click()
                expect(page.locator("#empty")).to_be_visible()
                assert support.request(run, "blue", "/v1/laps", b"1,60000\n") == (200, {"stored": 1})
                assert support.request(run, "red", "/v1/laps", b"1,71425\n") == (200, {"stored": 1})
                expect(page.locator("#latest")).to_have_text("1:11.425")
            expect(page.locator("#signal")).to_contain_text("Connection lost")
            expect(page.locator("#latest")).to_have_text("1:11.425")
            with support.service(binary, run):
                assert support.request(run, "red", "/v1/laps", b"2,73100\n") == (200, {"stored": 1})
                expect(page.locator("#latest")).to_have_text("1:13.100")
                expect(page.locator("#average")).to_have_text("1:12.262")
                expect(page.locator("#total")).to_have_text("2")
                page.close()
    print("Paddock v2 trial: empty, red observer, service stop and restart passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("--paddock", type=Path,
                        help="compiled Paddock v2; isolated Linux loopback only")
    args = parser.parse_args()
    with sync_playwright() as pw:
        chrome = pw.chromium.launch()
        print("Chromium", chrome.version)
        check(chrome, args.previous.resolve(), args.current.resolve())
        ordered_actions(chrome, args.current.resolve())
        if args.paddock:
            paddock(chrome, args.current.resolve(), args.paddock.resolve())
        chrome.close()
