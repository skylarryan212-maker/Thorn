"""Separate performance experiment: real lexer and end-to-end check, not a release speed claim."""

import argparse
import hashlib
import os
from pathlib import Path
import statistics
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]


def run(wrapper, argv, data=b""):
    p = subprocess.run([wrapper, *argv], input=data, capture_output=True, timeout=120)
    if p.returncode:
        raise RuntimeError((argv, p.returncode, p.stderr[:900]))
    elapsed, memory = map(int, p.stderr.split())
    if memory <= 0:
        raise RuntimeError("invalid wait4 memory reading")
    return p.stdout, elapsed, memory


def paired(wrapper, a, b, data=b"", micro=False):
    results = [[], []]
    for i in range(6):
        for key in (i % 2, 1 - i % 2):
            out, ns, memory = run(wrapper, [a, b][key], data)
            if not micro and out:
                raise RuntimeError("unexpected output from check")
            results[key].append((int(out) if micro else ns, memory))
    for name, samples in zip(("Rust", "Thorn"), results):
        times, memory = zip(*samples)
        print(name, "median ms:", statistics.median(times) / 1e6,
              "median peak RSS KiB:", statistics.median(memory), "samples:", samples, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage_dir", type=Path, help="output directory passed to build.py --out")
    args = p.parse_args()
    stage = args.stage_dir.resolve() / "stage2/thorn"
    os.chdir(ROOT)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        release = work / "target/release"
        subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "--target-dir",
                        work / "target"], check=True)
        subprocess.run(["rustc", "--edition", "2021", "-O", "bootstrap/lexer_bench.rs",
                        "--extern", f"thorn={release / 'libthorn.rlib'}", "-L", release / "deps",
                        "-o", work / "rust"], check=True)
        src = (ROOT / "bootstrap/scanner.th").read_text()
        (work / "scanner.th").write_text(src + "\nscan([],true)\n")
        code = subprocess.check_output([stage, "emit-c", "--v1", work / "scanner.th"])
        (work / "scanner.c").write_bytes(code)
        subprocess.run(["gcc", "-O3", "-std=gnu11", "-DTHORN_PLAIN_MALLOC=1", "-I", work, "-I",
                        stage.parent, "bootstrap/lexer_bench.c", "-lm", "-o", work / "thorn"], check=True)
        paths = sorted(p for pattern in ["tests/run/*.th", "tests/v1/run/*.th", "bench/tasks*/*/sol.th"]
                       for p in ROOT.glob(pattern))
        wrapper = work / "measure-process"
        subprocess.run(["gcc", "-O2", "bootstrap/measure_process.c", "-o", wrapper], check=True)
        data = "".join(f"{x}\n" for x in paths).encode()
        rust, thorn = [work / "rust"], [work / "thorn"]
        before = run(wrapper, rust + ["dump"], data)[0]
        after = run(wrapper, thorn + ["dump"], data)[0]
        if not before or before != after:
            raise RuntimeError("scanner boundaries or token classes differ")
        print("lexer: files", len(paths), "tokens", before.count(b"\n"),
              "class/span SHA256", hashlib.sha256(before).hexdigest())
        paired(wrapper, rust, thorn, data, micro=True)
        # This includes reading a program, type checking it and process startup.
        for path in ["bench/tasks/22-nbody/sol.th", "bootstrap/engine.th"]:
            print("check --v1", path, flush=True)
            opts = ["check", "--v1", path]
            paired(wrapper, [release / "thorn", *opts], [stage, *opts])


if __name__ == "__main__":
    main()
