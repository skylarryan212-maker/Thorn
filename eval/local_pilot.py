"""No-cost operational probe, never a primary trial. Separate capture (no execution) from grading."""

import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
from adapters import Model
from experiment import Corpus, LANGS, canonical, exercise, jsonl, messages, sha
from judge import RemoteJudge
from report import check_wire
from pilot import P, plan
import run
import headroom


def bundle(corpus):
    design = plan(corpus)
    key = design["task"]
    spec = run.git("show", run.BASE + ":spec/thorn.md").decode("utf-8")
    return {
        "scope": "unscored-local-dev-capture-v1",
        "corpus": run.MARK,
        "language": run.BASE,
        "task": key,
        "params": P,
        "spec_sha256": sha(spec.encode()),
        "messages": {lg: messages(corpus.public(key, lg), lg, spec) for lg in LANGS},
    }


def outside(path, corpus=None):
    p = path.resolve()
    if p.is_relative_to(run.ROOT.resolve()) or (corpus and p.is_relative_to(corpus.root)):
        raise ValueError("private artifact must stay outside both repositories")
    return p


def load_json(path):
    return json.loads(path.read_bytes())


def file_sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def enrollment(cfg):
    keys = {
        "kind",
        "id",
        "model",
        "base_url",
        "revision",
        "tokenizer_revision",
        "sampling",
        "weight_manifest_sha256",
        "engine_sha256",
        "template_sha256",
        "count_endpoint_usd",
        "usd_per_million",
    }
    if (
        set(cfg) != keys
        or cfg["kind"] != "llamacpp"
        or not re.fullmatch("[a-z0-9_-]{1,40}", cfg["id"])
    ):
        raise ValueError("only a pinned, no-cost local llama.cpp pilot is supported")
    for k, width in (
        ("revision", 40),
        ("tokenizer_revision", 40),
        ("weight_manifest_sha256", 64),
        ("engine_sha256", 64),
        ("template_sha256", 64),
    ):
        if not re.fullmatch("[a-f0-9]{" + str(width) + "}", cfg[k]):
            raise ValueError("missing local " + k)
    if (
        cfg["count_endpoint_usd"] != 0
        or cfg["usd_per_million"] != {"input": "0", "cached_input": "0", "output": "0"}
        or cfg["sampling"] != {"temperature": 0.4, "top_p": 0.95, "top_k": 40}
    ):
        raise ValueError("local pilot is zero-charge with one fixed common sampler")
    Model(cfg, P)  # verifies the loopback endpoint; performs no request


def capture(a):
    data = load_json(a.bundle)
    cfg = load_json(a.model)
    enrollment(cfg)
    if (
        sha(canonical(cfg)) != a.enrollment_sha256
        or sha(canonical(data)) != a.bundle_sha256
        or data["scope"] != "unscored-local-dev-capture-v1"
        or data["corpus"] != run.MARK
        or data["language"] != run.BASE
        or data["params"] != P
        or set(data["messages"]) != set(LANGS)
    ):
        raise ValueError("bundle or enrollment differs from independently locked commitments")
    if (
        file_sha(a.engine_archive) != cfg["engine_sha256"]
        or sha(canonical({a.weights.name: file_sha(a.weights)})) != cfg["weight_manifest_sha256"]
    ):
        raise ValueError("runtime archive or weight artifact differs from enrollment")
    if run.git("status", "--porcelain", "--", "eval").strip():
        raise ValueError("use clean checked-out harness")
    out = outside(a.out)
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    header = {
        "scope": data["scope"],
        "bundle_sha256": a.bundle_sha256,
        "enrollment_sha256": a.enrollment_sha256,
        "model": cfg,
        "harness": run.git("rev-parse", "HEAD").decode().strip(),
        "started_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "status": "generation only; no code executed or scored",
    }
    (out / "capture.json").write_bytes(canonical(header) + b"\n")
    for lg in LANGS:
        with (out / (lg + ".wire.jsonl")).open("xb") as native:

            def log(event, detail):
                native.write(canonical({"event": event, "utc": run.now(), **detail}) + b"\n")
                native.flush()
                os.fsync(native.fileno())

            answer = Model(cfg, P, audit=log).complete(data["messages"][lg])
            with (out / (lg + ".answer.json")).open("xb") as f:
                f.write(canonical(answer) + b"\n")
        # No model-generated text or task detail in stdout.
        print(lg, json.dumps(answer["usage"], sort_keys=True), flush=True)


def grade(a):
    corpus = Corpus(a.corpus, run.MARK)
    data = bundle(corpus)
    hdr = load_json(a.capture / "capture.json")
    cfg = hdr["model"]
    enrollment(cfg)
    if (
        sha(canonical(data)) != hdr["bundle_sha256"]
        or sha(canonical(cfg)) != hdr["enrollment_sha256"]
        or hdr["enrollment_sha256"] != a.enrollment_sha256
        or hdr["harness"] != run.git("rev-parse", "HEAD").decode().strip()
        or run.git("status", "--porcelain", "--", "eval").strip()
    ):
        raise ValueError("cannot regrade a changed pilot enrollment, bundle or harness")
    judge = RemoteJudge(a.image, a.judge_connection)
    judge.preflight(run.BASE)
    headroom.check(judge)
    key = data["task"]
    spec = run.git("show", run.BASE + ":spec/thorn.md").decode("utf-8")
    grades = {}
    ids = set()
    if not all(
        (a.capture / (language + ".answer.json")).is_file()
        and (a.capture / (language + ".wire.jsonl")).is_file()
        for language in LANGS
    ):
        raise ValueError("do not grade incomplete capture")
    for lg in LANGS:
        task = corpus.public(key, lg)
        answer = load_json(a.capture / (lg + ".answer.json"))
        es = [{"event": "start"}]

        class Recorded:
            def complete(self, prompt):
                if prompt != data["messages"][lg]:
                    raise ValueError("capture prompt differs from freeze")
                return answer

        exercise(
            task=task,
            lang=lg,
            spec=spec,
            adapter=Recorded(),
            judge=judge,
            hidden=lambda: corpus.hidden(key),
            attempts=1,
            log=lambda e, d: es.append({"event": e, **d}),
        )
        check_wire(jsonl(a.capture / (lg + ".wire.jsonl")), es, cfg, P, task, lg, spec, ids)
        grades[lg] = es[-1]
    with outside(a.out, corpus).open("xb") as f:
        f.write(
            canonical({"scope": "operational only; not primary results", "grades": grades}) + b"\n"
        )
    print("Independently graded five preselected dev pilot programs; no additional inference.")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    subs = p.add_subparsers(dest="command", required=True)
    a = subs.add_parser("export")
    a.add_argument("--corpus", required=True, type=Path)
    a.add_argument("--out", required=True, type=Path)
    a = subs.add_parser("capture")
    for k in ("bundle", "model", "engine-archive", "weights", "out"):
        a.add_argument("--" + k, required=True, type=Path)
    for k in ("bundle-sha256", "enrollment-sha256"):
        a.add_argument("--" + k, required=True)
    a = subs.add_parser("grade")
    for k in ("corpus", "capture", "judge-connection", "out"):
        a.add_argument("--" + k, required=True, type=Path)
    for k in ("image", "enrollment-sha256"):
        a.add_argument("--" + k, required=True)
    a = p.parse_args()
    os.umask(0o077)
    if a.command == "export":
        corpus = Corpus(a.corpus, run.MARK)
        data = bundle(corpus)
        with outside(a.out, corpus).open("xb") as f:
            f.write(canonical(data) + b"\n")
        print("Private visible-only dev bundle sha256:", sha(canonical(data)))
    elif a.command == "capture":
        capture(a)
    else:
        grade(a)


if __name__ == "__main__":
    main()
