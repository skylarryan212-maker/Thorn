"""Relay desktop. The installed native Thorn command owns the entire snapshot."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tkinter as tk
from tkinter import filedialog, ttk

HERE = Path(__file__).resolve().parent
COMMAND = HERE / ("relay.exe" if sys.platform == "win32" else "relay")
LIMIT = 8192
INK, PAPER, GREY = "#122332", "#f6f7f8", "#486072"


def read_small(path):
    with path.open("rb") as stream:
        data = stream.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError("Choose a file of at most 8 KiB.")
    try:
        return data.decode("utf-8-sig")
    except UnicodeError:
        raise ValueError("Use a UTF-8 file.") from None


def save(path, state):
    payload = state.encode("utf-8")
    if len(payload) > LIMIT:
        raise ValueError("The recording is too large to save.")
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as scratch:
        temp = Path(scratch) / "session.tmp"
        with temp.open("xb") as stream:
            stream.write(payload)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temp, path)


def request(state, event):
    payload = json.dumps({"state": state, "feed": "", "event": event}, ensure_ascii=False)
    result = subprocess.run(
        [COMMAND], input=payload.encode(), capture_output=True, timeout=5,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    if result.returncode:
        raise ValueError("The installed Thorn command failed. Check the installation.")
    view = json.loads(result.stdout)
    if "error" in view:
        raise ValueError(view["error"])
    return view


class Dashboard:
    def __init__(self, root, path):
        self.root, self.path = root, path
        self.state = None
        self.read_only = False
        root.title("Relay   /   Race telemetry")
        root.minsize(560, 470)
        root.configure(bg=PAPER)
        root.columnconfigure(0, weight=1)
        root.rowconfigure(3, weight=1)
        style = ttk.Style(root)
        style.theme_use("clam")
        style.configure("TButton", padding=(12, 8), font="TkDefaultFont")
        style.configure("Save.TButton", background="#acf267", foreground=INK)
        style.map("Save.TButton", background=[("active", "#ccffa1")])
        style.configure("Treeview", rowheight=30, background="white",
                        fieldbackground="white", foreground=INK, borderwidth=0)
        style.configure("Treeview.Heading", padding=7, background="#e3e9ee",
                        foreground=INK, font="TkHeadingFont")
        header = tk.Frame(root, bg=INK, padx=20, pady=14)
        header.grid(row=0, sticky="ew")
        self.title = tk.Label(header, bg=INK, fg="white", font=("Helvetica", 15, "bold"))
        self.title.pack(side="left")
        self.open = ttk.Button(header, text="Open CSV   Ctrl+O", command=self.choose)
        self.open.pack(side="right")

        metrics = tk.Frame(root, bg=INK, padx=20, pady=12)
        metrics.grid(row=1, sticky="ew")
        self.metrics = {}
        for i, key in enumerate(("latest", "best", "average")):
            metrics.columnconfigure(i, weight=1, uniform="metric")
            caption = tk.Label(metrics, text=key.upper(), bg=INK, fg="#b4cad7")
            caption.grid(row=0, column=i, sticky="w")
            value = tk.Label(metrics, bg=INK, fg="#bdfa7a" if i == 1 else "white",
                             font=("Consolas", 19, "bold"))
            value.grid(row=1, column=i, sticky="w")
            self.metrics[key] = value
        self.average = caption

        form = tk.Frame(root, bg=PAPER, padx=20, pady=12)
        form.grid(row=2, sticky="ew")
        root.event_add("<<RelayAccept>>", "<Return>")
        root.event_add("<<RelayOpen>>", "<Control-o>")
        self.entries = {}
        for i, (key, title) in enumerate((("target", "Target (ms)"), ("window", "Average (laps)"))):
            form.columnconfigure(i, weight=1)
            tk.Label(form, text=title, bg=PAPER, fg=GREY).grid(row=0, column=i, sticky="w")
            entry = ttk.Entry(form, width=12, font="TkFixedFont")
            entry.grid(row=1, column=i, padx=(0, 12), ipady=4, sticky="ew")
            entry.bind("<<RelayAccept>>", self.edit)
            self.entries[key] = entry
        self.apply = ttk.Button(form, text="Save settings", style="Save.TButton", command=self.edit)
        self.apply.grid(row=1, column=2, sticky="se")
        table = ttk.Frame(root)
        table.grid(row=3, sticky="nsew", padx=20)
        self.table = ttk.Treeview(table, columns=("Lap", "Time", "vs target (s)"),
                                  show="headings", height=8, selectmode="browse")
        scroll = ttk.Scrollbar(table, command=self.table.yview)
        self.table.configure(yscrollcommand=scroll.set)
        scroll.pack(side="right", fill="y")
        self.table.pack(fill="both", expand=True)
        for key in self.table["columns"]:
            self.table.heading(key, text=key)
            self.table.column(key, anchor="center", width=160, minwidth=85)
        self.table.tag_configure("alternate", background="#f1f5f7")
        self.status = tk.Label(root, anchor="w", justify="left", bg=PAPER, fg=GREY, wraplength=500)
        self.status.grid(row=4, sticky="ew", padx=20, pady=10)
        root.bind("<<RelayOpen>>", self.choose)
        root.bind("<Control-Return>", self.edit)
        root.bind("<Escape>", lambda _e: self.entries["target"].focus_set())

        try:
            initial = read_small(path) if path.exists() else None
            view = request(initial, {"type": "restore"})
        except (OSError, ValueError, subprocess.TimeoutExpired):
            self.read_only = True
            view = request(None, {"type": "restore"})
        self.show(view)
        self.entries["target"].focus_set()
        self.note("Offline. Open a lap,ms recording or edit the sample target.")

    def note(self, message, failed=False):
        if self.read_only:
            message = "Read-only: saved data unavailable or newer. Original untouched. " + message
        self.status.configure(text=message, fg="#982b23" if failed or self.read_only else GREY)

    def show(self, view):
        self.state = view["state"]
        self.title.configure(text=f"RELAY    /    {view['source']}   ·   {len(view['rows'])} laps")
        self.average.configure(text=f"MEAN   /   LAST {view['count']}")
        for name, label in self.metrics.items():
            label.configure(text=view[name])
        for name, entry in self.entries.items():
            entry.delete(0, "end")
            entry.insert(0, str(view[name]))
        if view["version"] == 1:
            self.entries["window"].configure(state="readonly")
        self.table.delete(*self.table.get_children())
        for index, row in enumerate(view["rows"]):
            self.table.insert("", "end", values=row[:3], tags=("alternate" if index % 2 else "main",))
        self.table.yview_moveto(0)

    def submit(self, event):
        try:
            view = request(self.state, event)
        except ValueError as exc:
            self.note(str(exc), True)
            return
        except (OSError, subprocess.TimeoutExpired):
            self.note("Could not run the installed command. Previous recording kept.", True)
            return
        if not self.read_only:
            try:
                save(self.path, view["state"])
            except (OSError, ValueError):
                self.note("Save failed. Previous recording and settings kept.", True)
                return
        self.show(view)
        self.note("Preview only." if self.read_only else "Saved locally. No upload.")

    def edit(self, _event=None):
        if any(len(v.get()) > 16 for v in self.entries.values()):
            self.note("Settings are too long. Use whole numbers.", True)
            return
        self.submit({"type": "edit", **{k: v.get() for k, v in self.entries.items()}})

    def choose(self, _event=None):
        name = filedialog.askopenfilename(parent=self.root, title="Open recording",
                                          filetypes=[("Lap recording", "*.csv"), ("All", "*")])
        if name:
            try:
                self.submit({"type": "load", "csv": read_small(Path(name))})
            except OSError:
                self.note("Recording could not be read.", True)
            except ValueError as exc:
                self.note(str(exc), True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, default=Path.home() / ".thorn-relay")
    args = parser.parse_args()
    window = tk.Tk()
    Dashboard(window, args.data / "session.json")
    window.mainloop()
