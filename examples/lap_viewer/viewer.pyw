"""Tk presentation host. CSV validation, ranking and timing all live in Thorn."""
import json
from pathlib import Path
import subprocess
import sys
import tkinter as tk
from tkinter import filedialog, font, ttk

HERE = Path(__file__).resolve().parent
BINARY = "lap_viewer.exe" if sys.platform == "win32" else "lap_viewer"
ENGINE = HERE / "target" / BINARY if (HERE / "thorn.toml").is_file() else HERE / BINARY
MAX_BYTES = 1 << 20
INK, MUTED, LIME, CANVAS, PANEL = "#f4f6fa", "#a4afc0", "#cbff63", "#10141a", "#1a202a"


def report(path):
    with path.open("rb") as stream:
        data = stream.read(MAX_BYTES + 1)
    if len(data) > MAX_BYTES:
        raise ValueError("Choose a CSV of at most 1 MiB.")
    try:
        data = data.decode("utf-8-sig").encode()
    except UnicodeError:
        raise ValueError("Save this file as UTF-8 CSV.") from None
    try:
        process = subprocess.run(
            [str(ENGINE)], input=data, capture_output=True, timeout=15, check=True,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
    except (OSError, subprocess.SubprocessError):
        raise ValueError("Cannot run the lap engine. Check the desktop installation.") from None
    result = json.loads(process.stdout)
    if "error" in result:
        raise ValueError(result["error"])
    return result


class Viewer:
    def __init__(self, root):
        self.root, self.cars = root, []
        self.family = font.nametofont("TkDefaultFont").actual("family")
        root.title("Pitwall  /  Lap viewer")
        root.minsize(750, 450)
        root.configure(bg=CANVAS, padx=22, pady=18)
        root.bind("<Control-o>", self.choose)
        style = ttk.Style(root)
        style.theme_use("clam")
        style.configure("Treeview", rowheight=34, background=PANEL, fieldbackground=PANEL,
                        foreground=INK, borderwidth=0, font=(self.family, 11))
        style.map("Treeview", foreground=[("selected", CANVAS)], background=[("selected", LIME)])
        style.configure("Treeview.Heading", padding=(5, 8), background="#27303d",
                        foreground=MUTED, borderwidth=0, font=(self.family, 9, "bold"))
        style.map("Treeview.Heading", background=[("active", "#27303d")])
        style.configure("TButton", borderwidth=0, padding=(13, 8), background=PANEL, foreground=INK)
        style.map("TButton", background=[("active", "#354353")])
        style.configure("Open.TButton", background=LIME, foreground=CANVAS)
        style.map("Open.TButton", background=[("active", "#ddff98")])
        top = tk.Frame(root, bg=CANVAS)
        top.pack(fill="x")
        self.label(top, "PITWALL    /    LAP VIEWER", LIME, 12).pack(side="left")
        ttk.Button(top, text="Open CSV", command=self.choose, style="Open.TButton").pack(side="right")
        ttk.Button(top, text="Load sample", command=self.sample).pack(side="right", padx=10)
        self.summary = self.label(root, "", INK, 19)
        self.summary.pack(fill="x", pady=(20, 4))
        self.info = self.label(root, "", MUTED, 10)
        self.info.pack(fill="x")
        tables = tk.Frame(root, bg=CANVAS)
        tables.pack(fill="both", expand=True, pady=(20, 12))
        tables.rowconfigure(1, weight=1)
        for i, weight in enumerate((5, 3)):
            tables.columnconfigure(i, weight=weight)
        self.label(tables, "STANDINGS", MUTED, 10).grid(row=0, column=0, sticky="w", pady=8)
        self.detail = self.label(tables, "LAPS", MUTED, 10)
        self.detail.grid(row=0, column=1, sticky="w")
        self.board = self.table(tables, 0, (("Pos", 42), ("Car", 124), ("Best", 95),
                                          ("Mean", 95), ("Gap", 90)))
        self.laps = self.table(tables, 1, (("Lap", 55), ("Time", 95), ("To best", 90)))
        self.board.bind("<<TreeviewSelect>>", self.select)
        self.status = self.label(root, "", MUTED, 10)
        self.status.pack(fill="x")
        self.sample()

    def label(self, parent, text, color, size):
        return tk.Label(parent, text=text, font=(self.family, size, "bold"),
                        fg=color, bg=CANVAS, anchor="w", padx=0)

    @staticmethod
    def table(parent, column, fields):
        box = tk.Frame(parent, bg=PANEL)
        box.grid(row=1, column=column, sticky="nsew", padx=(0, 16 if column == 0 else 0))
        tree = ttk.Treeview(box, columns=[name for name, _ in fields], show="headings",
                            selectmode="browse", height=9)
        for name, width in fields:
            tree.heading(name, text=name, anchor="w")
            tree.column(name, width=width, minwidth=35, anchor="w")
        bar = ttk.Scrollbar(box, orient="vertical", command=tree.yview)
        tree.configure(yscrollcommand=bar.set)
        bar.pack(side="right", fill="y")
        tree.pack(fill="both", expand=True)
        return tree

    def choose(self, event=None):
        name = filedialog.askopenfilename(parent=self.root, title="Open lap times",
                                          filetypes=(("CSV", "*.csv"), ("All files", "*")))
        if name:
            self.load(Path(name))

    def sample(self):
        self.load(HERE / "sample.csv")

    def load(self, path):
        try:
            data = report(path)
        except (OSError, ValueError) as e:
            self.status.configure(text=f"Not loaded: {e}", fg="#ffada0")
            return
        self.cars = data["cars"]
        winner = self.cars[0]
        self.summary.configure(text=f"{winner['best']}    {winner['car']}  /  fastest lap")
        self.info.configure(text=f"{path.name}    /    {len(self.cars)} cars    /    {data['total']} laps")
        self.status.configure(text="Select a car for its laps.    Ctrl+O to open a UTF-8 CSV: car,lap,ms",
                              fg=MUTED)
        self.board.delete(*self.board.get_children())
        for i, c in enumerate(self.cars, 1):
            self.board.insert("", "end", iid=str(i), values=(i, c["car"], c["best"], c["mean"], c["gap"]))
        self.board.selection_set("1")
        self.board.focus("1")
        self.board.focus_set()

    def select(self, event=None):
        ids = self.board.selection()
        if not ids:
            return
        car = self.cars[int(ids[0]) - 1]
        self.detail.configure(text="LAPS    /    " + car["car"])
        self.laps.delete(*self.laps.get_children())
        for row in car["laps"]:
            self.laps.insert("", "end", values=row)
        self.laps.yview_moveto(0)


if __name__ == "__main__":
    window = tk.Tk()
    Viewer(window)
    window.mainloop()
