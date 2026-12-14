"""Exercise two installed Tk applications with one disposable user profile."""
from contextlib import contextmanager
import json
from pathlib import Path
import runpy
import sys
import tempfile
from unittest.mock import patch

previous, current = (Path(arg).resolve() for arg in sys.argv[1:])


@contextmanager
def launch(directory, profile):
    app = runpy.run_path(str(directory / "dashboard.pyw"))
    root = app["tk"].Tk()
    root.withdraw()
    try:
        dashboard = app["Dashboard"](root, profile / "session.json")
        root.update()
        yield dashboard
    finally:
        root.destroy()


def set_value(entry, text):
    entry.delete(0, "end")
    entry.insert(0, text)


def choose(ui, path):
    with patch("tkinter.filedialog.askopenfilename", return_value=str(path)):
        ui.open.invoke()
        ui.root.update()


with tempfile.TemporaryDirectory(prefix="relay-user-") as folder:
    profile = Path(folder)
    saved = profile / "session.json"
    invalid = profile / "bad.csv"
    with launch(previous, profile) as ui:
        assert not ui.read_only and ui.metrics["best"]["text"] == "1:11.425"
        assert str(ui.entries["window"]["state"]) == "readonly"
        choose(ui, previous / "stint.csv")
        assert len(ui.table.get_children()) == 12
        assert ui.metrics["latest"]["text"] == "1:11.100"
        set_value(ui.entries["target"], "71300")
        ui.apply.invoke()
        assert ui.table.set(ui.table.get_children()[0], "vs target (s)") == "-0.200"
    first = saved.read_bytes()
    assert json.loads(first)["version"] == 1
    with launch(current, profile) as ui:
        assert ui.entries["target"].get() == "71300" and ui.entries["window"].get() == "5"
        assert len(ui.table.get_children()) == 12
        assert ui.metrics["best"]["text"] == "1:10.995"
        assert saved.read_bytes() == first  # no rewrite on launch
        # A withdrawn Tk window has no system keyboard focus. Exercise its
        # registered keyboard actions without synthesizing input on the desktop.
        target, span = ui.entries.values()
        assert "<Key-Return>" in ui.root.event_info("<<RelayAccept>>")
        assert "<Control-Key-o>" in ui.root.event_info("<<RelayOpen>>")
        assert ui.root.bind("<Control-Return>")
        assert target.bind("<<RelayAccept>>") and span.bind("<<RelayAccept>>")
        set_value(span, "0")
        ui.apply.invoke()
        assert "Average window" in ui.status["text"] and saved.read_bytes() == first
        set_value(span, "2")
        # Dispatch through Tk's Return binding, not a call to Dashboard.edit.
        span.event_generate("<<RelayAccept>>")
        ui.root.update()
        assert ui.metrics["average"]["text"] == "1:11.047", ui.status["text"]
        second = saved.read_bytes()
        assert json.loads(second)["version"] == 2
        for content, message in [(b"lap,ms\n1,1", "Time"), (b"X" * 8193, "8 KiB"),
                                 (b"\xff", "UTF-8"), (b"foo", "lap,ms")]:
            invalid.write_bytes(content)
            choose(ui, invalid)
            assert message in ui.status["text"] and saved.read_bytes() == second
            assert ui.metrics["average"]["text"] == "1:11.047"
        with patch("os.replace", side_effect=OSError):
            set_value(target, "10001")
            ui.apply.invoke()
        assert "Save failed" in ui.status["text"] and saved.read_bytes() == second
    with launch(current, profile) as ui:
        assert ui.entries["window"].get() == "2" and ui.entries["target"].get() == "71300"
        assert ui.metrics["average"]["text"] == "1:11.047"
    with launch(previous, profile) as ui:
        assert ui.read_only
        ui.apply.invoke()
        assert saved.read_bytes() == second
    saved.write_bytes(b"broken")
    with launch(current, profile) as ui:
        assert ui.read_only
        choose(ui, current / "stint.csv")
        assert saved.read_bytes() == b"broken"

print("Installed Tk: sample, CSV, settings, keyboard, bad input, save failure, upgrade and retention passed")
