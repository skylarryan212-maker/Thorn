"""Build the hidden acceptance suites for the laps project from the Python references.

For milestone k, every case runs `python -m laps ARGS` from ref/python/mK in a fresh directory
holding the case's input files. The expected stdout and exit status are what the reference prints;
for an error case the reference must also exit 1, print nothing to stdout and print the stated
message on stderr. Writes hidden/mK.json.

Usage: python make_hidden.py
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent

FILES = {
    "laps.csv": (HERE / "starter" / "python" / "fixtures" / "laps.csv").read_text(encoding="utf-8"),
    "min.csv": "car,lap,ms\nAce,1,70500\nAce,2,70101\nBee,1,69900\nCat,1,71200\nCat,2,70800\nCat,3,70950\n",
    "even.csv": "car,lap,ms\nDot,1,71000\nDot,2,73001\nDot,3,72000\nDot,4,70500\n",
    "dup.csv": "car,lap,ms\nVega,1,70000\nVega,1,70500\n",
    "t3.csv": "car,lap,ms\nVega,1,71425\nOrion,1,71900\nAtlas,1,72100\nVega,2,72000\nOrion,2,72300\nAtlas,2,72400\n",
    "slow.csv": "car,lap,ms\nKite,1,65123\nBolt,1,66500\nKite,2,64010\nBolt,2,61009\n",
    "edge.csv": "car,lap,ms\nZip,1,125004\nNeo,1,59999\nZip,2,599999\n",
    "ty.csv": "car,lap,ms,tyre\nVega,1,73200,M\nComet,1,73010,S\nVega,2,71425,S\nComet,2,72460,S\nVega,3,72120,H\nComet,3,72190,M\nVega,4,71900,S\n",
    "ty2.csv": "car,lap,ms,tyre\nZed,1,80000,H\nZed,2,79000,H\nAmy,1,78000,M\n",
    "badtyre.csv": "car,lap,ms,tyre\nVega,1,70000,X\n",
    "short4.csv": "car,lap,ms,tyre\nVega,1,70000\n",
    "long3.csv": "car,lap,ms\nVega,1,70000,S\n",
    "badhead.csv": "car,lap,ms,tyres\nVega,1,70000,S\n",
    "d3.csv": "driver,lap,ms\nVega,1,71425\nComet,1,72190\nVega,2,71900\n",
    "tyd.csv": "driver,lap,ms,tyre\nVega,1,73200,M\nComet,1,73010,S\nVega,2,71425,S\nComet,2,72460,S\n",
    "badcar.csv": "car,lap,ms\nVe ga,1,70000\n",
    "pilot.csv": "pilot,lap,ms\nVega,1,70000\n",
    "short3d.csv": "driver,lap,ms\nVega,1\n",
}

USAGE = {
    1: "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps car FILE CAR",
    3: "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps car FILE CAR | laps tyres FILE",
    4: "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE",
}

# (id, args, expected error message or None)
CASES = {
    1: [
        ("summary", "summary laps.csv", None),
        ("table", "table laps.csv", None),
        ("summary-3-cars", "summary min.csv", None),
        ("summary-min-2", "summary --min-laps 2 min.csv", None),
        ("table-min-2", "table --min-laps 2 min.csv", None),
        ("table-min-3", "table --min-laps 3 min.csv", None),
        ("summary-min-4-empty", "summary --min-laps 4 min.csv", None),
        ("table-min-1", "table --min-laps 1 laps.csv", None),
        ("table-even-median", "table even.csv", None),
        ("min-0", "summary --min-laps 0 min.csv", USAGE[1]),
        ("min-word", "table --min-laps x min.csv", USAGE[1]),
        ("min-no-file", "summary --min-laps 2", USAGE[1]),
        ("car", "car laps.csv Vega", None),
        ("dup", "summary dup.csv", "line 3: lap out of order"),
    ],
    2: [
        ("gap-3-cars", "table t3.csv", None),
        ("pad-table", "table slow.csv", None),
        ("pad-car", "car slow.csv Kite", None),
        ("edge-table", "table edge.csv", None),
        ("edge-car", "car edge.csv Zip", None),
        ("summary-slow", "summary slow.csv", None),
        ("gap-min-2", "table --min-laps 2 t3.csv", None),
        ("table", "table laps.csv", None),
        ("summary-min-2", "summary --min-laps 2 min.csv", None),
        ("car", "car laps.csv Comet", None),
    ],
    3: [
        ("summary-tyres", "summary ty.csv", None),
        ("tyres", "tyres ty.csv", None),
        ("car-tyres", "car ty.csv Vega", None),
        ("car-tyres-2", "car ty.csv Comet", None),
        ("table-tyres", "table ty.csv", None),
        ("summary-no-tyres", "summary laps.csv", None),
        ("tyres-no-tyres", "tyres laps.csv", None),
        ("car-no-tyres", "car laps.csv Vega", None),
        ("tyres-order", "tyres ty2.csv", None),
        ("summary-min-4", "summary --min-laps 4 ty.csv", None),
        ("bad-tyre", "summary badtyre.csv", "line 2: bad tyre"),
        ("short-record", "summary short4.csv", "line 2: expected car,lap,ms,tyre"),
        ("long-record", "summary long3.csv", "line 2: expected car,lap,ms"),
        ("bad-header", "summary badhead.csv", "line 1: expected car,lap,ms"),
        ("tyres-usage", "tyres", USAGE[3]),
        ("gap-3-cars", "table t3.csv", None),
        ("pad-table", "table slow.csv", None),
    ],
    4: [
        ("summary", "summary laps.csv", None),
        ("table", "table laps.csv", None),
        ("driver", "driver laps.csv Vega", None),
        ("car-alias", "car laps.csv Vega", None),
        ("driver-header", "summary d3.csv", None),
        ("driver-header-tyres", "tyres tyd.csv", None),
        ("driver-tyres", "driver tyd.csv Vega", None),
        ("summary-tyres", "summary ty.csv", None),
        ("no-such-driver", "driver laps.csv Zed", "no such driver: Zed"),
        ("bad-driver", "summary badcar.csv", "line 2: bad driver"),
        ("bad-header", "summary pilot.csv", "line 1: expected driver,lap,ms"),
        ("short-record", "summary short3d.csv", "line 2: expected driver,lap,ms"),
        ("short-record-tyres", "summary short4.csv", "line 2: expected driver,lap,ms,tyre"),
        ("usage", "lap laps.csv", USAGE[4]),
        ("gap-3-cars", "table t3.csv", None),
        ("table-min-2", "table --min-laps 2 min.csv", None),
        ("pad-car-alias", "car slow.csv Kite", None),
        ("bad-tyre", "summary badtyre.csv", "line 2: bad tyre"),
    ],
}


def run_reference(milestone: int, args: list[str], workdir: Path) -> subprocess.CompletedProcess:
    env = dict(os.environ, PYTHONPATH=str(HERE / "ref" / "python" / f"m{milestone}"))
    return subprocess.run(
        [sys.executable, "-m", "laps", *args],
        cwd=workdir, env=env, capture_output=True, text=True, encoding="utf-8",
    )


def main() -> None:
    out_dir = HERE / "hidden"
    out_dir.mkdir(exist_ok=True)
    for milestone, cases in CASES.items():
        suite = []
        for case_id, arg_text, error in cases:
            args = arg_text.split()
            files = {name: FILES[name] for name in args if name in FILES}
            with tempfile.TemporaryDirectory() as tmp:
                for name, text in files.items():
                    Path(tmp, name).write_text(text, encoding="utf-8", newline="\n")
                done = run_reference(milestone, args, Path(tmp))
            stdout = done.stdout.replace("\r\n", "\n")
            if error is None:
                assert done.returncode == 0, (milestone, case_id, done.stderr)
            else:
                assert done.returncode == 1 and not stdout.strip(), (milestone, case_id, stdout)
                assert error in done.stderr, (milestone, case_id, done.stderr, error)
            suite.append({
                "id": f"m{milestone}-{case_id}",
                "args": args,
                "files": files,
                "stdout": stdout,
                "exit": done.returncode,
                "stderr_contains": error,
            })
        path = out_dir / f"m{milestone}.json"
        path.write_text(json.dumps(suite, indent=1) + "\n", encoding="utf-8", newline="\n")
        print(f"{path.name}: {len(suite)} cases")


if __name__ == "__main__":
    main()
