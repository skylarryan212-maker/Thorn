"""Report how much ordinary Thorn the independent compiler currently accepts.

This checks a finite corpus, not every possible program. A compiler
accepting an invalid input, or an error in an opted-in fixture, fails.
Run from the root of a clean checkout on a supported bootstrap host.
"""

import collections
import json
from pathlib import Path
import resource
import subprocess
import tempfile


def bounded():
    # The debug allocator deliberately retains freed blocks.
    resource.setrlimit(resource.RLIMIT_AS, (640 * 1024 * 1024,) * 2)
    resource.setrlimit(resource.RLIMIT_CPU, (5, 5))


def fixture(path):
    test = path.with_suffix(".in")
    if path.parts[0] == "tests":
        data = test.read_bytes() if test.is_file() else b""
        if path.parent.name == "panic":
            # Same exit status and expected diagnostic fragment as golden.rs.
            headers = path.read_bytes().splitlines()[:2]
            first = headers[0]
            if first.startswith(b"# panic: "):
                return "panic", data, (101, first.removeprefix(b"# panic: "))
            if first.startswith(b"# exit: "):
                message = next((s.removeprefix(b"# stderr: ") for s in headers
                                if s.startswith(b"# stderr: ")), b"")
                return "exit", data, (int(first.removeprefix(b"# exit: ")), message)
            raise ValueError(f"missing panic/exit header: {path}")
        if path.with_suffix(".out").is_file():
            return "run", data, path.with_suffix(".out").read_bytes()
    if path.parts[0] == "bench" and path.parts[1].startswith("tasks"):
        stem = path.parent / "tests/1"
        return "bench", stem.with_suffix(".in").read_bytes(), stem.with_suffix(".out").read_bytes()
    if path == Path("examples/squares.th"):
        return "example", b"", b"55\n"
    return None


def execute(source, case, cwd):
    kind, data, expected = case
    exe = cwd / "program"
    c = subprocess.run(
        ["gcc", "-std=gnu11", "-O0", "-ffp-contract=off", "-DTHORN_DEBUG_ALLOC",
         "-DTHORN_PLAIN_MALLOC=1", "-Ibootstrap", "-Icompiler/runtime",
         "-x", "c", "-", "-lm", "-o", exe],
        input=source, capture_output=True, timeout=30,
    )
    if c.returncode:
        return f"cc: {c.stderr[:240]!r}"
    try:
        run = subprocess.run([exe], cwd=cwd, input=data, capture_output=True,
                             preexec_fn=bounded, timeout=10)
    except subprocess.TimeoutExpired:
        return "timeout"
    if kind in ("panic", "exit"):
        code, part = expected
        if run.returncode == code and part in run.stderr:
            return None
    elif run.returncode == 0:
        if (run.stdout.rstrip() == expected.rstrip() if kind == "bench"
                else run.stdout == expected):
            return None
    return f"exit {run.returncode}, stdout={run.stdout[:160]!r}, stderr={run.stderr[:160]!r}"


def primary(path, standard, independent):
    # Rejection alone is not proof of language parity. Distinguish a
    # supported error from rejected-but-unimplemented syntax/semantics.
    try:
        diag = json.loads(standard.stdout)["diagnostics"][0]
        line = diag["span"]["start"]["line"]
        msg = diag["message"]
        name = Path(diag["path"]).relative_to(Path(path).parent).with_suffix("").as_posix()
    except (json.JSONDecodeError, IndexError, KeyError, TypeError, ValueError):
        return [False, False, "(no primary diagnostic)", ""]
    detail = independent.stderr.decode("utf-8", "replace").rstrip()
    prefix = f"{name}:{line}: "
    site = f": {prefix}" in detail or f"\n{prefix}" in detail
    exact = site and detail.endswith(prefix + msg) and not independent.stdout
    return [site, exact, msg, detail.split(": runtime error: ")[-1][:256]]


def measure(work, paths, cli, engine, env, fixtures=False):
    results = {}
    diagnostics = {}
    json_results = {}
    failures = {}
    passed = collections.Counter()
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        for path in sorted(paths):
            if path.parts[0] == "bootstrap":
                continue
            if path.is_absolute() or ".." in path.parts or path.is_symlink():
                raise ValueError(f"invalid source {path}")
            standard = subprocess.run([cli, "check", "--v1", "--diagnostic-format", "json", path],
                                      capture_output=True, timeout=30)
            independent = subprocess.run([engine, "emit-c", "--v1", path], env=env, capture_output=True, timeout=30)
            key = str(path)
            reason = independent.stderr.decode("utf-8", errors="replace").strip().split(": ")[-1]
            results[key] = [standard.returncode, independent.returncode,
                            len(independent.stdout), reason[:200]]
            if standard.returncode:
                diagnostics[key] = primary(path, standard, independent)
                candidate = subprocess.run(
                    [engine, "check", "--v1", "--diagnostic-format", "json", path],
                    env=env, capture_output=True, timeout=30,
                )
                if candidate.returncode != 1 or candidate.stderr:
                    failures[key] = "wrong check exit, or unstructured error"
                try:
                    ref = json.loads(standard.stdout)
                    actual = json.loads(candidate.stdout)
                    r = ref["diagnostics"][0]
                    a = actual["diagnostics"][0]
                    same_site = r["path"] == a["path"] and r["span"]["start"]["line"] == a["span"]["start"]["line"]
                    json_results[key] = [same_site, same_site and r["message"] == a["message"], ref == actual]
                    if ref != actual:
                        failures[key] = "structured diagnostic differs"
                except (json.JSONDecodeError, IndexError, KeyError, TypeError):
                    failures[key] = "missing structured diagnostic"

            if standard.returncode not in (0, 1) or independent.returncode not in (0, 101):
                failures[key] = "unexpected compiler exit"
            elif standard.returncode and not independent.returncode:
                failures[key] = "invalid input accepted"
            elif not standard.returncode and independent.returncode:
                failures[key] = "valid input rejected"
            elif fixtures and not standard.returncode and not independent.returncode:
                case = fixture(path)
                if case is not None:
                    error = execute(independent.stdout, case, Path(tmp))
                    if error:
                        failures[key] = error
                    else:
                        passed[case[0]] += 1

    counts = collections.Counter((r[0], r[1]) for r in results.values())
    print(f"ordinary sources: {len(results)}; valid accepted: {counts[0,0]}; "
          f"valid unsupported: {counts[0,101]}; invalid rejected: {counts[1,101]}")
    print(f"fixture checks: {dict(passed)}; failures: {len(failures)}")
    for key, error in failures.items():
        print(key, error)
    print("Diagnostic file-stem + line, then primary message (NOT full rendering):",
          sum(s[0] for s in diagnostics.values()), sum(s[1] for s in diagnostics.values()))
    print("Structured diagnostic cases, same file+line, message too, entire JSON object:",
          len(json_results), *(sum(row[i] for row in json_results.values()) for i in range(3)))
    return {"structured": json_results, "diagnostics": diagnostics, "sources": results, "fixtures_passed": passed, "failures": failures}
