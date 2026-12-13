"""Run drive.py for several runs, at most JOBS at a time, in the order given.

Usage: python run_queue.py --jobs 4 RUN [RUN ...]
"""
import argparse
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("runs", nargs="+")
    args = parser.parse_args()
    waiting = list(args.runs)
    running = {}
    while waiting or running:
        while waiting and len(running) < args.jobs:
            run = waiting.pop(0)
            out = (HERE / "runs" / run / "driver.out").open("w", encoding="utf-8")
            running[run] = (subprocess.Popen([sys.executable, str(HERE / "drive.py"), run], cwd=HERE,
                                             stdout=out, stderr=subprocess.STDOUT, env=os.environ.copy()), out)
            print(f"{time.strftime('%H:%M:%S')} started {run}", flush=True)
        for run, (proc, out) in list(running.items()):
            if proc.poll() is not None:
                out.close()
                del running[run]
                print(f"{time.strftime('%H:%M:%S')} finished {run} with exit {proc.returncode}", flush=True)
        time.sleep(5)


if __name__ == "__main__":
    main()
