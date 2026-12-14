"""Replay the same maintenance steps through the shipped CLI and two controls.

All writes go to temporary copies explicitly owned by this test. The query
process is deliberately given an unusable C compiler and no program is run
until its read-only results have been checked.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

EXAMPLE = Path(__file__).resolve().parent
OUTPUT = "Vega: 7300 mL\nAster: 470 mL\nNorth: 350 mL\n"
UPDATED = "Vega: 7300 mL\nAster: 550 mL\nNorth: 350 mL\n"


def command(executable, cwd, *args, query=False, ok=True):
    env = os.environ.copy()
    if query:
        env["THORN_CC"] = "phase19-no-native-compiler-expected"
    proc = subprocess.run([executable, *args], cwd=cwd, env=env,
                          capture_output=True, text=True, encoding="utf-8", timeout=120)
    assert (proc.returncode == 0) == ok, (args, proc.stdout, proc.stderr)
    return proc.stdout


def query(exe, cwd, *args, ok=True):
    text = command(exe, cwd, "query", *args, query=True, ok=ok)
    report = json.loads(text)
    assert report["version"] == 1
    return report


def files(cwd):
    return {p.relative_to(cwd).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(cwd.rglob("*")) if p.is_file()}


def fixture(out):
    out.mkdir()
    for name in ("thorn.toml", "thorn.lock"):
        shutil.copyfile(EXAMPLE / name, out / name)
    for name in ("src", "tests", "vendor"):
        shutil.copytree(EXAMPLE / name, out / name)
    for path in (out / "src").glob("*.th"):
        raw = path.read_text(encoding="utf-8")
        path.write_bytes(("# Véga estimate stays text\r\n" + raw.replace("\n", "\r\n")).encode())
    path = out / "src/main.th"
    path.write_bytes(path.read_bytes() + b'note="estimate {{estimate}}"\r\n')
    return out


def symbol(exe, path, name):
    report = query(exe, path, "symbols", name)
    matched = [s for s in report["items"] if s["name"] == name]
    assert len(matched) == 1, report
    return report["snapshot"], matched[0]


def offsets(plan, word):
    return {(edit["at"]["file"], edit["at"]["start"]) for edit in plan["edits"]
            if edit["old"] == word}


def planned_edits(exe, cwd):
    snapshot, target = symbol(exe, cwd, "burn.estimate")
    assert target["kind"] == "function" and target["types"] == ["(burn.Stint,int)->int"], target
    assert target["at"]["line"] == 4 and target["at"]["column"] == 1
    declaration_id = target["id"]

    refs = query(exe, cwd, "refs", snapshot, declaration_id)
    assert refs["complete"] and refs["total"] == 4 and not refs["truncated"], refs
    assert sorted(x["roles"][0] for x in refs["items"]) == ["call", "call", "call", "value"]
    assert all(x["definitions"] == [declaration_id] and x["exact"] for x in refs["items"])
    assert all(x["definitionCount"] == 1 and not x["definitionsTruncated"] for x in refs["items"])
    at = refs["items"][1]["at"]
    read = query(exe, cwd, "inspect", at["file"], str(at["start"]))
    assert read["site"]["definitions"] == [declaration_id]

    # The identical word in the sensor correction really binds to a local
    # parameter, not to the function being renamed.
    _, shadow = symbol(exe, cwd, "estimate")
    parameter = shadow["id"]
    assert shadow["kind"] == "parameter" and shadow["types"] == ["int"]
    shadow_refs = query(exe, cwd, "refs", snapshot, parameter)["items"]
    assert len(shadow_refs) == 1 and shadow_refs[0]["definitions"] == [parameter]
    assert query(exe, cwd, "rename", snapshot, parameter, "target", ok=False)["error"]["code"] == "QUERY_RENAME"

    deps = query(exe, cwd, "deps")
    assert deps["snapshot"] == snapshot and deps["total"] == 2
    assert [(x["name"], x["version"], x["direct"]) for x in deps["items"]] == [
        ("pitfuel", "1.1.0", True), ("trackscale", "0.3.0", False)]
    assert all(x["pin"].startswith("sha256:") and len(x["pin"]) == 71 for x in deps["items"])
    _, stint = symbol(exe, cwd, "burn.Stint")
    type_refs = query(exe, cwd, "refs", snapshot, stint["id"])["items"]
    assert {"construct", "type"} <= {r for hit in type_refs for r in hit["roles"]}
    _, vendored = symbol(exe, cwd, "pkg.pitfuel.burned")
    assert query(exe, cwd, "rename", snapshot, vendored["id"], "chosen",
                 ok=False)["error"]["code"] == "QUERY_RENAME"

    for collision in ("pad", "print", "estimate", "type", "_hidden"):
        refusal = query(exe, cwd, "rename", snapshot, declaration_id, collision, ok=False)
        assert refusal["error"]["code"] == "QUERY_RENAME" and "edits" not in refusal
    plan = query(exe, cwd, "rename", snapshot, declaration_id, "forecast_burn")
    assert plan["validated"] and plan["coverage"]["checkedRoots"] == 2
    expected = {
        "src/burn.th": [b"\nestimate("],
        "src/report.th": [b".estimate(reserve)", b".estimate\r"],
        "tests/fuel.th": [b".estimate(math.Stint(12000", b".estimate(math.Stint(410"],
    }
    loci = set()
    for name, fragments in expected.items():
        raw = (cwd / name).read_bytes()
        loci.update((name, raw.index(frag) + 1) for frag in fragments)
    assert len(plan["edits"]) == 5 and offsets(plan, "estimate") == loci, plan
    assert query(exe, cwd, "rename", snapshot, declaration_id, "forecast_burn") == plan
    return plan


def ambiguities(exe, base):
    main = base / "src/main.th"
    snapshot, sym = symbol(exe, base, "burn.estimate")
    target = sym["id"]

    # Merely changing disk bytes, even outside the declaration, invalidates
    # the previous snapshot. Keep the worktree exact during a refused action.
    raw = main.read_bytes()
    main.write_bytes(raw.replace(b"\r\n", b"\n"))
    after = files(base)
    stale = query(exe, base, "rename", snapshot, target, "forecast_burn", ok=False)
    assert stale["error"]["code"] == "QUERY_STALE" and stale["snapshot"] != snapshot
    assert files(base) == after
    main.write_bytes(raw)

    broken = [base / "tests" / f"{name}.th" for name in ("broken", "also_broken")]
    for path in broken:
        path.write_text("print(\n", encoding="utf-8")
    parsed = query(exe, base, "snapshot")
    assert parsed["coverage"]["checkedRoots"] == 2 and parsed["coverage"]["roots"] == 4
    diagnostics = [d for x in parsed["problems"] for d in x["diagnostics"]]
    assert sorted((d["code"], d["path"]) for d in diagnostics) == [
        ("THORN_PARSE", "tests/also_broken.th"), ("THORN_PARSE", "tests/broken.th")
    ], diagnostics
    before = files(base)
    refusal = query(exe, base, "rename", parsed["snapshot"], target, "forecast_burn", ok=False)
    assert refusal["error"]["code"] == "QUERY_RENAME" and files(base) == before
    for path in broken:
        path.unlink()

    main.write_bytes(b"use dormant\n" + raw)
    dormant = base / "src/dormant.th"
    dormant.write_text("use burn as b\nunseen(x)=b.estimate(x,0)\n", encoding="utf-8")
    h, sym = symbol(exe, base, "burn.estimate")
    report = query(exe, base, "refs", h, sym["id"])
    assert not report["complete"] and report["unresolved"] >= 1
    _, unchecked = symbol(exe, base, "dormant.unseen")
    assert report["coverage"]["uninstantiated"] >= 1 and unchecked["types"] == []
    refusal = query(exe, base, "rename", h, sym["id"], "forecast_burn", ok=False)
    assert "not checked" in refusal["error"]["message"]
    dormant.unlink()

    other = base / "src/other.th"
    other.write_text("type Stint(start:int)\nestimate(s:Stint,margin:int):int=s.start+margin\n",
                     encoding="utf-8")
    main.write_text("use burn as b\nuse other as o\nwork(x)=x.estimate(0)\n"
                    "print(work(b.Stint(27,10)),work(o.Stint(9)))\n", encoding="utf-8")
    h, sym = symbol(exe, base, "burn.estimate")
    rs = query(exe, base, "refs", h, sym["id"])
    multi = [x for x in rs["items"] if len(x["definitions"]) == 2]
    assert not rs["complete"] and len(multi) == 1 and not multi[0]["exact"], rs
    assert "ambiguous binding" in query(exe, base, "rename", h, sym["id"], "forecast_burn",
                                         ok=False)["error"]["message"]
    other.unlink()

    main.write_text("use burn as b\n" + "print(b.estimate(b.Stint(30,10),0))\n" * 66,
                    encoding="utf-8")
    h, sym = symbol(exe, base, "burn.estimate")
    rs = query(exe, base, "refs", h, sym["id"])
    assert rs["total"] == 70 and rs["truncated"] and len(rs["items"]) == 24
    refusal = query(exe, base, "rename", h, sym["id"], "forecast_burn", ok=False)
    assert "64-edit" in refusal["error"]["message"] and "edits" not in refusal

    main.write_text("inc(n:int):int=n+1\ndec(n:int):int=n-1\n"
                    "apply(f:int->int,x:int):int=f(x)\nprint(apply(inc,8),apply(dec,8))\n",
                    encoding="utf-8")
    indirect = query(exe, base, "snapshot")
    assert indirect["coverage"]["observedIndirectCalls"] >= 1, indirect
    raw_local = main.read_bytes()
    i = raw_local.index(b"=f(x)") + 1
    view = query(exe, base, "inspect", "src/main.th", str(i))
    assert view["site"]["exact"] and view["site"]["roles"] == ["indirect"]
    main.write_text("type Weather=Dry|Rain\nx=Dry\n"
                    "adjust(margin:int):[int]=[50].map{_+margin}\n"
                    "print(adjust(7))\n", encoding="utf-8")
    for name in ("Dry", "margin"):
        h, sym = symbol(exe, base, name)
        partial = query(exe, base, "refs", h, sym["id"])
        assert not partial["complete"] and partial["unresolved"] == 1, partial
    print("Stale bytes, parser error, uncalled generic, ambiguous specializations, result bounds and indirect calls passed")

    # A modified vendored source is not the version whose digest was pinned.
    dep = base / "vendor/trackscale/src/lib.th"
    dep.write_bytes(dep.read_bytes() + b"\n# edited locally\n")
    assert "stale thorn.lock" in query(exe, base, "deps", ok=False)["error"]["message"]


def wide_definitions(exe, base):
    # A single method token resolves to ten different module functions.
    # The definition asked about sorts after the eight-item display cap.
    modules = [f"m{i}" for i in range(10)]
    for module in modules:
        (base / f"src/{module}.th").write_text(
            "type Rec(n:int)\nscore(x:Rec,k:int):int=x.n+k\n", encoding="utf-8"
        )
    main = ("".join(f"use {module}\n" for module in modules) + "work(x)=x.score(1)\n"
            + "".join(f"print(work({module}.Rec({i})))\n" for i, module in enumerate(modules)))
    (base / "src/main.th").write_bytes(main.encode())
    before = files(base)
    h, sym = symbol(exe, base, "m9.score")
    assert sym["types"] == ["(m9.Rec,int)->int"], sym
    refs = query(exe, base, "refs", h, sym["id"])
    assert not refs["complete"] and not refs["truncated"] and refs["total"] == 1, refs
    at, = refs["items"]
    byte = main.index(".score") + 1
    assert at["at"]["file"] == "src/main.th" and at["at"]["start"] == byte
    inspection = query(exe, base, "inspect", "src/main.th", str(byte))["site"]
    for site in (at, inspection):
        assert not site["exact"] and site["definitionCount"] == 10
        assert site["definitionsTruncated"] and len(site["definitions"]) == 8
    assert sym["id"] not in inspection["definitions"]
    assert at["definitions"] == inspection["definitions"][:7] + [sym["id"]], refs
    refusal = query(exe, base, "rename", h, sym["id"], "mark_score", ok=False)
    assert "ambiguous binding" in refusal["error"]["message"] and "edits" not in refusal
    assert files(base) == before


def root_modes(exe, work):
    def new(name, native=False):
        base = work / name
        (base / "src").mkdir(parents=True)
        manifest = f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "v1"\n'
        if native:
            manifest += 'native = "library-v1"\n'
        (base / "thorn.toml").write_text(manifest, encoding="utf-8")
        return base

    def check_error(base, path, checked, roots, *args):
        reference = json.loads(command(exe, base, "check", "--diagnostic-format", "json", *args,
                                       query=True, ok=False))["diagnostics"]
        result = query(exe, base, "snapshot")
        assert result["coverage"]["checkedRoots"] == checked and result["coverage"]["roots"] == roots
        assert len(reference) == 1 and reference[0]["code"] == "THORN_TYPE", reference
        assert [d for x in result["problems"] for d in x["diagnostics"]] == [
            {**reference[0], "path": path}
        ], result
        return result["snapshot"]

    # Adding uncalled annotated functions as extra roots can infer record
    # fields that neither the application nor a test program can infer.
    app = new("root_app")
    main = app / "src/main.th"
    record = b"type Engine(reading)\nunused():Engine=Engine(4)\n"
    healthy = b"calcvalue(x:int):int=x+2\nprint(calcvalue(7))\n"
    main.write_bytes(record + healthy)
    before = files(app)
    h = check_error(app, "src/main.th", 0, 1)
    fail = query(exe, app, "rename", h, f"src/main.th@{len(record)}", "processvalue", ok=False)
    assert "edits" not in fail and files(app) == before

    main.write_bytes(b"unused(x:int):int=x\n" + healthy)
    _, uncalled = symbol(exe, app, "unused")
    assert uncalled["types"] == [], uncalled
    _, target = symbol(exe, app, "calcvalue")
    (app / "tests").mkdir()
    (app / "tests/root.th").write_bytes(record + b"print(0)\n")
    before = files(app)
    h = check_error(app, "tests/root.th", 1, 2, "--v1", "tests/root.th")
    fail = query(exe, app, "rename", h, target["id"], "processvalue", ok=False)
    assert fail["error"]["code"] == "QUERY_RENAME" and "edits" not in fail and files(app) == before

    # Source libraries do need the extra typed public roots. C-exporting
    # libraries must enforce the exact C signature and effects instead.
    library = new("root_library")
    (library / "src/lib.th").write_bytes(record)
    assert query(exe, library, "snapshot")["coverage"]["checkedRoots"] == 1
    _, public = symbol(exe, library, "lib.unused")
    assert public["types"] == ["()->lib.Engine"], public

    native = new("root_native", native=True)
    lib = native / "src/lib.th"
    lib.write_bytes(b"calcvalue(x:int):int=x+2\n")
    check_error(native, "src/lib.th", 0, 1)
    lib.write_bytes(b"calcvalue(s:str):int!str=Ok(1)\n")
    assert query(exe, native, "snapshot")["coverage"]["checkedRoots"] == 1
    _, exported = symbol(exe, native, "lib.calcvalue")
    assert exported["types"] == ["(str)->int!str"], exported


def apply_preview(path, plan):
    """The test driver applies a verified plan, not the query tool."""
    grouped = {}
    for edit in plan["edits"]:
        grouped.setdefault(edit["at"]["file"], []).append(edit)
    for name, edits in grouped.items():
        file = path / name
        raw = file.read_bytes()
        for edit in sorted(edits, key=lambda e: -e["at"]["start"]):
            lo, hi = edit["at"]["start"], edit["at"]["end"]
            assert raw[lo:hi].decode() == edit["old"]
            raw = raw[:lo] + edit["new"].encode() + raw[hi:]
        file.write_bytes(raw)


def nested_package(exe, app):
    # A nested project's files can live below src/, but remain owned by
    # their package, not by the application that verified the pin.
    shutil.copytree(app / "vendor", app / "src/pinned")
    edit(app, {"thorn.toml": [(b'"vendor/pitfuel"', b'"src/pinned/pitfuel"')]})
    command(exe, app, "lock", query=True)
    before = files(app)
    snapshot, picked = symbol(exe, app, "pkg.pitfuel.burned")
    assert picked["at"]["file"] == "src/pinned/pitfuel/src/lib.th", picked
    p = query(exe, app, "rename", snapshot, picked["id"], "used_fuel", ok=False)
    assert p["error"]["code"] == "QUERY_RENAME" and "edits" not in p
    assert files(app) == before


def edit(path, changes):
    for name, edits in changes.items():
        p = path / name
        text = p.read_bytes()
        for old, new in edits:
            assert old in text, (name, old)
            text = text.replace(old, new)
        p.write_bytes(text)


def replay(thorn, work, guarded, plan):
    text_only = fixture(work / "thorn-text-only")
    rust = work / "rust"
    shutil.copytree(EXAMPLE / "reference", rust, ignore=shutil.ignore_patterns("target"))
    arms = [(thorn, guarded, "thorn-query"), (thorn, text_only, "thorn-text"),
            ("cargo", rust, "rust-text")]

    def run_all(label, expected):
        for exe, cwd, arm in arms:
            if arm == "rust-text":
                command(exe, cwd, "test", "--offline", "--locked", "--quiet")
                actual = command(exe, cwd, "run", "--offline", "--locked", "--quiet")
            else:
                command(exe, cwd, "test")
                actual = command(exe, cwd, "run")
            assert actual == expected, (arm, label, actual)
        print(label, "3/3 implementations and all tests matched")

    run_all("baseline", OUTPUT)
    apply_preview(guarded, plan)
    edit(text_only, {"src/burn.th": [(b"\nestimate(", b"\nforecast_burn(")],
                     "src/report.th": [(b".estimate", b".forecast_burn")],
                     "tests/fuel.th": [(b"math.estimate", b"math.forecast_burn")]})
    edit(rust, {"src/burn.rs": [(b"fn estimate(", b"fn forecast_burn(")],
                "src/report.rs": [(b".estimate(", b".forecast_burn("),
                                  (b"Stint::estimate", b"Stint::forecast_burn")],
                "tests/fuel.rs": [(b".estimate(", b".forecast_burn(")]})
    assert all(p.read_bytes() == (text_only / p.relative_to(guarded)).read_bytes()
               for d in ("src", "tests") for p in (guarded / d).glob("*.th"))
    run_all("rename", OUTPUT)

    for path in (guarded, text_only):
        edit(path, {"src/burn.th": [(b"fuel.reserve(reserve)", b"fuel.reserve(max(reserve,200))")],
                    "tests/fuel.th": [(b'!="220"', b'!="410"')]})
    edit(rust, {"src/burn.rs": [(b"fuel::reserve(reserve)", b"fuel::reserve(reserve.max(200))")],
                "tests/fuel.rs": [(b"forecast_burn(10),\n        220", b"forecast_burn(10),\n        410")]})
    run_all("reserve floor", UPDATED)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", type=Path, required=True)
    parser.add_argument("--query-only", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="thorn-strategy-") as folder:
        root = Path(folder)
        thorn = args.thorn.resolve()
        app = fixture(root / "thorn-query")
        before = files(app)
        plan = planned_edits(thorn, app)
        assert files(app) == before and not (app / "target").exists()
        print("Read-only preview: 5 edits, 2 pinned packages, 4 function references, 2 checked roots")
        ambiguities(thorn, fixture(root / "refusals"))
        wide_definitions(thorn, fixture(root / "wide"))
        root_modes(thorn, root)
        nested_package(thorn, fixture(root / "nested"))
        bridge = root / "native-query"
        shutil.copytree(EXAMPLE.parent / "bridge", bridge, ignore=shutil.ignore_patterns("target"))
        before = files(bridge)
        h, native = symbol(thorn, bridge, "native.label")
        assert native["at"]["file"] == "<native>/bridge.abi" and native["kind"] == "function"
        refusal = query(thorn, bridge, "rename", h, native["id"], "label_text", ok=False)
        assert refusal["error"]["code"] == "QUERY_RENAME" and files(bridge) == before
        if not args.query_only:
            replay(thorn, root, app, plan)


if __name__ == "__main__":
    main()
