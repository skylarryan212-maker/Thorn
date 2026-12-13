"""Exercise real Tk widgets, file loading and the shipped native executable."""
import runpy
import sys
import tempfile
from pathlib import Path

base = Path(__file__).resolve().parents[1]
app = runpy.run_path(str((Path(sys.argv[1]) if len(sys.argv) > 1 else base) / "viewer.pyw"))
root = app["tk"].Tk()
if sys.platform == "win32":
    root.withdraw()  # CI can construct and drive the controls off-screen.
viewer = app["Viewer"](root)
root.update()
try:
    assert viewer.summary["text"].startswith("1:11.425    Vega")
    assert len(viewer.board.get_children()) == 4
    viewer.board.selection_set("2")
    root.update()
    assert "Comet" in viewer.detail["text"]
    assert viewer.laps.set(viewer.laps.get_children()[3], "Time") == "1:11.937"
    with tempfile.TemporaryDirectory() as d:
        path = Path(d) / "stint.csv"
        path.write_bytes("car,lap,ms\r\nBrûlée,1,79222\r\n".encode("utf-8-sig"))
        viewer.load(path)
        root.update()
        assert "Brûlée" in viewer.detail["text"]
        path.write_bytes(b"car,lap,ms\nWrong,1,0\n")
        viewer.load(path)
        assert "Line 2" in viewer.status["text"] and "Brûlée" in viewer.detail["text"]
        path.write_bytes(b"\xff")
        viewer.load(path)
        assert "UTF-8" in viewer.status["text"]
        path.write_bytes(b"x" * (2**20 + 1))
        viewer.load(path)
        assert "1 MiB" in viewer.status["text"]
        viewer.sample()
        root.update()
        assert "Vega" in viewer.detail["text"]
    print("Tk desktop smoke passed")
finally:
    root.destroy()
