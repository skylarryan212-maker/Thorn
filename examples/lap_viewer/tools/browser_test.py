"""Exercise the packaged web viewer in headless Chromium (optional Playwright)."""
import functools
import os
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import statistics
import tempfile
import threading
import zipfile

from playwright.sync_api import expect, sync_playwright


class Handler(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def test(browser, url):
    timings = []
    for i in range(7):
        # Fresh context and network cache, same browser process.
        page = browser.new_page(viewport={"width": 390 if i == 6 else 1120, "height": 810})
        page.add_init_script("""window.ready = new Promise(resolve => {
            const observer = new MutationObserver(() => {
                if (document.querySelector("#session:not([hidden]) #laps tr")) {
                    observer.disconnect();
                    requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now())));
                }
            });
            observer.observe(document, {childList:true, subtree:true, attributes:true});
        })""")
        page.goto(url)
        expect(page.locator("#time")).to_have_text("1:11.425")
        timings.append(page.evaluate("window.ready"))
        if i < 6:
            page.close()
    print(browser.version, "navigation through two animation frames after sample (ms):",
          [round(t) for t in timings], "median", round(statistics.median(timings)))
    expect(page.locator("#total")).to_have_text("20")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.get_by_role("button", name="Comet").click()
    expect(page.locator("#detail")).to_have_text("Comet")
    expect(page.locator("#laps tr").nth(3)).to_contain_text("1:11.937")

    def upload(content):
        page.locator("#file").set_input_files({"name": "laps.csv", "mimeType": "text/csv", "buffer": content})

    upload("car,lap,ms\r\nBrûlée,1,79222\r\n".encode("utf-8-sig"))
    expect(page.locator("#leader")).to_have_text("Brûlée")
    upload(b"car,lap,ms\nWrong,1,0\n")
    expect(page.locator("#error")).to_contain_text("Line 2")
    expect(page.locator("#leader")).to_have_text("Brûlée")
    upload(b"\xff")
    expect(page.locator("#error")).to_contain_text("UTF-8")
    upload(b"x" * (2**20 + 1))
    expect(page.locator("#error")).to_contain_text("1 MiB")
    page.get_by_role("button", name="Load sample").click()
    expect(page.locator("#leader")).to_have_text("Vega")
    expect(page.locator("#error")).to_be_empty()
    print("Chromium web smoke passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as pw:
        with zipfile.ZipFile(Path(__file__).resolve().parents[1] / "target/web.zip") as z:
            z.extractall(folder)
        handler = functools.partial(Handler, directory=folder)
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                browser = pw.chromium.launch(executable_path=os.getenv("THORN_CHROMIUM"))
                test(browser, f"http://127.0.0.1:{server.server_port}/")
                browser.close()
            finally:
                server.shutdown()
