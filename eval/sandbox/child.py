"""OCI image entrypoint only: not a security boundary by itself. No host fallback."""

import base64
import json
import os
import resource
import signal
import subprocess
import sys
import tempfile
from pathlib import Path

CAP = 65536


def launch(argv, data, compile=False):
    cpu = 15 if compile else 2

    def limits():
        resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu + 1))
        resource.setrlimit(
            resource.RLIMIT_FSIZE, ((32 * 1024 * 1024,) * 2) if compile else ((CAP + 1,) * 2)
        )
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

    with tempfile.TemporaryFile(dir="/work") as out, tempfile.TemporaryFile(dir="/work") as err:
        proc = subprocess.Popen(
            argv,
            stdin=subprocess.PIPE,
            stdout=out,
            stderr=err,
            start_new_session=True,
            preexec_fn=limits,
        )
        try:
            try:
                proc.communicate(data, timeout=20 if compile else 4)
            except subprocess.TimeoutExpired:
                return {
                    "status": "timeout",
                    "detail": "Compilation timed out." if compile else "Program timed out.",
                }
            if out.tell() > CAP or err.tell() > CAP or proc.returncode == -signal.SIGXFSZ:
                return {"status": "output_limit", "detail": "Output exceeded the byte limit."}
            err.seek(0)
            out.seek(0)
            if proc.returncode in (-signal.SIGXCPU,):
                return {"status": "timeout", "detail": "CPU allowance exhausted."}
            if proc.returncode:
                return {
                    "status": "compile" if compile else "runtime",
                    "detail": "exit "
                    + str(proc.returncode)
                    + ": "
                    + err.read(3000).decode("utf-8", "replace"),
                }
            return {"status": "ok", "out": base64.b64encode(out.read(CAP)).decode("ascii")}
        finally:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait()


def main():
    if os.getuid() != 65534 or os.getcwd() != "/work" or not Path("/opt/THORN_REVISION").exists():
        raise SystemExit("use the disposable OCI runner")
    doc = json.loads(sys.stdin.buffer.read(512 * 1024))
    if doc == {"probe": True}:
        tools = {
            "py": ["python3", "--version"],
            "js": ["node", "--version"],
            "rs": ["rustc", "--version"],
            "cpp": ["g++", "--version"],
            "c": ["gcc", "--version"],
            "th": ["thorn", "version"],
        }
        return {
            "language_revision": Path("/opt/THORN_REVISION").read_text().strip(),
            "tools": {
                k: subprocess.check_output(v, timeout=4, text=True).splitlines()[0]
                for k, v in tools.items()
            },
        }
    lang = doc["language"]
    source = doc["source"]
    inp = doc["stdin"]
    if (
        lang not in ("th", "py", "js", "rs", "cpp")
        or len(source.encode()) > 131072
        or len(inp.encode()) > 131072
    ):
        raise SystemExit("invalid payload")
    src = "main." + lang
    Path(src).write_text(source, encoding="utf-8")
    compile = {
        "th": ["thorn", "build", src, "-o", "/work/prog"],
        "rs": ["rustc", "--edition=2021", "-C", "opt-level=0", src, "-o", "/work/prog"],
        "cpp": ["g++", "-std=c++17", "-O0", src, "-o", "/work/prog"],
        "js": ["node", "--check", src],
        "py": ["python3", "-I", "-m", "py_compile", src],
    }[lang]
    compiled = launch(compile, b"", compile=True)
    if compiled["status"] != "ok":
        return compiled
    argv = {"py": ["python3", "-I", src], "js": ["node", src]}.get(lang, ["/work/prog"])
    return launch(argv, inp.encode())


if __name__ == "__main__":
    print(json.dumps(main()))
