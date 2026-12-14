"""Build a native installation and compare real commands to an independent model."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from install import BINARY, install


def clock(ms):
    return f"{ms // 60000}:{ms // 1000 % 60:02}.{ms % 1000:03}"


def verify(desktop, web):
    pairs = []

    def send(event, board=None, bad=False):
        previous = board or {"state": None, "feed": ""}
        raw = json.dumps({"event": event, "state": previous["state"], "feed": previous["feed"]})
        result = subprocess.run([desktop / BINARY], input=raw.encode(), capture_output=True,
                                timeout=10, check=True)
        assert not result.stderr
        value = json.loads(result.stdout)
        assert ("error" in value) == bad, value
        pairs.append([raw, value])
        return value

    def check(board, laps, target, window):
        deltas = [ms - target for _, ms in laps]
        expected = [[n, clock(ms), ("+" if d > 0 else "-" if d < 0 else "")
                     + f"{abs(d) // 1000}.{abs(d) % 1000:03}", d]
                    for (n, ms), d in zip(laps, deltas)]
        assert board["rows"] == expected[::-1]
        assert board["latest"] == clock(laps[-1][1])
        assert board["best"] == clock(min(ms for _, ms in laps))
        tail = laps[-window:]
        assert board["count"] == len(tail)
        assert board["average"] == clock(sum(ms for _, ms in tail) // len(tail))

    initial = send({"type": "restore"})
    assert initial["source"] == "Sample" and initial["version"] == 2
    for size in [1, 5, 17, 256]:
        laps = [(10**9 - size + i + 1, 1200000 - (i * 38761 % 1190001)) for i in range(size)]
        csv = "lap,ms\r\n" + "".join(f"{lap},{ms}\r\n" for lap, ms in laps)
        local = send({"type": "load", "csv": csv}, initial)
        assert len(local["state"].encode()) <= 8192
        check(local, laps, 72000, 5)
        edit = send({"type": "edit", "target": "10000", "window": "20"}, local)
        check(edit, laps, 10000, 20)
        live = send({"type": "observe", "body": '{"ms":10000,"lap":1}'}, edit)
        check(live, [(1, 10000)], 10000, 20)
        assert live["state"] == edit["state"]
        assert send({"type": "offline"}, live) == edit
        assert send({"type": "restore"}, live) == edit
        if size == 256:
            full = dict(edit, feed=csv)
            live = send({"type": "observe", "body": '{"lap":1000000000,"ms":10000}'}, full)
            check(live, laps[:-1] + [(10**9, 10000)], 10000, 20)
            send({"type": "load", "csv": csv + "1000000000,10000\n"}, edit, bad=True)
    for raw in ("null", "{}", '{"version":3}', '{"version":1,"version":2}', "not saved"):
        send({"type": "restore"}, {"state": raw, "feed": ""}, bad=True)
    for raw in ("not json", '{"lap":"1","ms":71425}', '{"lap":1.5,"ms":71425}', '{"lap":1}'):
        send({"type": "observe", "body": raw}, initial, bad=True)
    for raw in ("", "lap,ms\n", "lap,ms\n1000000001,10000", "lap,ms\n1,1200001", "lap,ms\n1,١"):
        send({"type": "load", "csv": raw}, initial, bad=True)
    print(f"{len(pairs)} installed native command checks passed")
    if web:
        subprocess.run(["node", Path(__file__).with_name("compare.mjs"), web],
                       input=json.dumps(pairs).encode(), check=True, timeout=45)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", type=Path, required=True)
    parser.add_argument("--web", type=Path, help="also replay in this installed web preview")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="relay-check-") as tmp:
        desktop = Path(tmp) / "installed app"
        install(args.thorn.resolve(), "desktop", desktop)
        verify(desktop, args.web)
