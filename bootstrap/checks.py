"""Behavior gates for the standalone stage, never a Rust fallback."""

import json
import os
from pathlib import Path
import resource
import shutil
import subprocess
import tomllib

import corpus
import semantics

ROOT = Path(__file__).resolve().parents[1]


def control(work, stage, env):
    # Only this isolated source copy is edited. A compiler with a canned
    # engine or a fallback to another executable would miss the marker.
    changed = work / "edited"
    changed.mkdir()
    for path in (ROOT / "bootstrap").glob("*.th"):
        shutil.copyfile(path, changed / path.name)
    module = changed / "engine.th"
    text = module.read_text()
    modified = text.replace('return "b_i("+str(n.id)+"LL)"',
                            'return "b_i("+str(n.id)+"LL /* edited */)"')
    if modified == text:
        raise RuntimeError("missing arithmetic emission control")
    module.write_text(modified)
    sample = changed / "example.th"
    sample.write_text("square(x:int)=x*x\nprint(square(7))\n")
    before = subprocess.check_output([stage, "emit-c", "--v1", sample], env=env, timeout=30)
    source = subprocess.check_output([stage, "emit-c", "--v1", module], env=env, timeout=120)
    exe = changed / "rebuilt"
    subprocess.run(["gcc", "-std=gnu11", "-I", stage.parent, "-x", "c", "-", "-lm", "-o", exe],
                   input=source, env=env, timeout=100, check=True)
    updated = subprocess.check_output([exe, sample], env=env, timeout=30)
    if b"/* edited */" not in updated or b"/* edited */" in before:
        raise RuntimeError("edited compiler did not propagate its source change")
    if subprocess.check_output([stage, "emit-c", "--v1", sample], env=env, timeout=30) != before:
        raise RuntimeError("compiler depends on another generation")
    print("Stage-2 emitted a changed compiler with changed behavior", flush=True)


def harnesses(work, stage):
    # Compile the repository's unchanged test programs, which are not
    # linked into any compiler. Their compile-time executable is stage 2.
    manifest = ROOT / "compiler"
    pkg = tomllib.loads((manifest / "Cargo.toml").read_text())["package"]
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(manifest), CARGO_PKG_VERSION=pkg["version"],
               CARGO_BIN_EXE_thorn=str(stage), THORN_ADAPTER_HEADERS=str(ROOT / "bootstrap"))
    abi = work / "libthorn.rlib"
    subprocess.run(["rustc", "--edition", "2021", "--crate-name", "thorn", "--crate-type", "rlib",
                    ROOT / "bootstrap/test_adapter.rs", "-o", abi], check=True, timeout=60, env=env)
    for test in ("diagnostic_cli", "output_cli", "projects", "no_alloc", "golden"):
        args = ["--extern", f"thorn={abi}"] if test in ("no_alloc", "golden") else []
        subprocess.run(["rustc", "--edition", pkg["edition"], "--test", *args,
                        manifest / f"tests/{test}.rs", "-o", work / test],
                       env=env, check=True, timeout=100)


def limit():
    os.sched_setaffinity(0, sorted(os.sched_getaffinity(0))[:2])
    resource.setrlimit(resource.RLIMIT_AS, (1_300_000_000, 1_300_000_000))
    resource.setrlimit(resource.RLIMIT_CPU, (90, 90))


def check_suite(work, stage, tools, test, *extra):
    scratch = work / (test + ("-web" if extra else "-test"))
    scratch.mkdir()
    env = dict(tools, TMPDIR=str(scratch), THORN_STAGE_TEST_CLI=str(stage),
               THORN_PROOF_BIN=str(scratch))
    result = subprocess.run([work / test, "--test-threads=1", "--nocapture", *extra],
                            env=env, cwd=ROOT, timeout=1200, capture_output=True, preexec_fn=limit if not extra else None)
    print(result.stdout.decode("utf-8", errors="replace"), flush=True)
    if result.returncode or b"test result: ok. 0 passed" in result.stdout:
        raise RuntimeError((test, result.stderr[:2400]))
    print(result.stderr.decode("utf-8", errors="replace"), flush=True)


def browser(work):
    tools = work / "browser-bin"
    tools.mkdir()
    for tool in ("zig", "node"):
        (tools / tool).symlink_to(shutil.which(tool))
    return dict(PATH=str(tools), HOME=str(work), LC_ALL="C",
                ZIG_GLOBAL_CACHE_DIR=str(work / "zig-global"),
                ZIG_LOCAL_CACHE_DIR=str(work / "zig-local"))


def verify(work, original, stage, env, web):
    print("Independent compiler under test:", stage, flush=True)
    print("Ordinary test PATH:", os.listdir(env["PATH"]), flush=True)
    harnesses(work, stage)
    for test in ("diagnostic_cli", "output_cli", "projects", "no_alloc"):
        check_suite(work, stage, env, test)
    if web:
        check_suite(work, stage, browser(work), "projects", "--ignored", "--exact",
                    "browser::run_the_generated_browser_command")
    subprocess.run([stage, "check", "--v1", "bootstrap/engine.th"],
                   env=env, cwd=ROOT, check=True, timeout=90)
    print("Stage-2 checked its own compiler source", flush=True)
    cursor = work / "cursor-hosted-only.th"
    fixture = (ROOT / "compiler/tests/fixtures/cursor_rules.th.txt").read_text()
    for name in ("p", "as", "use", "no_alloc"):
        cursor.write_text(fixture.replace("parser p:", f"parser {name}:", 1))
        restricted = subprocess.run([stage, "check", "--v1", "--diagnostic-format=json", cursor],
                                    env=env, timeout=30, capture_output=True)
        if restricted.returncode != 1:
            raise RuntimeError(f"standalone parser must reject hosted-only cursor {name}")
        diagnostic, = json.loads(restricted.stdout)["diagnostics"]
        if (diagnostic["code"] != "THORN_PARSE"
                or diagnostic["message"] != "parser cursor notation is not supported by the experimental standalone compiler"
                or diagnostic["help"] != "use the Rust-hosted Thorn compiler with --v1"
                or diagnostic["span"]["start"] != {"line": 2, "column": 1}):
            raise RuntimeError(f"wrong standalone cursor diagnostic for {name}: {diagnostic}")
    print("Stage-2 reports the hosted-only cursor boundary", flush=True)
    control(work, stage, env)
    semantics.verify(ROOT, work, stage, original, env)
    # Compare classifications and actual structured error payloads, not
    # merely whether an invalid program was rejected for some reason.
    paths = [p for tree in ("tests", "examples", "bench", "compiler", "docs", "eval")
             for p in Path(tree).rglob("*.th")]
    result = corpus.measure(work, paths, original, stage, env, fixtures=True)
    (work / "corpus.json").write_text(json.dumps(result, indent=2, sort_keys=True))
    if not paths or not result["structured"] or result["failures"]:
        raise RuntimeError(result["failures"])
    check_suite(work, stage, env, "golden")
    print("Independent stage-2 behavior gates passed", flush=True)
