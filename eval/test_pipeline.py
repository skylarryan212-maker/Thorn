"""End-to-end synthetic CLI run. Never opens the real corpus or contacts/executes any model."""

import contextlib
import io
import itertools
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import report
import run
from adapters import Model
from experiment import PublicTask
from test_eval import config, fake_transport


class InventedCorpus:
    rows = {
        f"toy-{i:02}": {"split": "dev", "group": f"family-{i:02}", "category": "wiring"}
        for i in range(20)
    }

    def public(self, key, lang):
        return PublicTask(
            key,
            "wiring",
            self.rows[key]["group"],
            "Synthetic wiring task, not a scored evaluation.",
            (("public", "answer"),),
            None,
        )

    def hidden(self, key):
        return iter([("independent hidden sentinel", "not sent to adapter")])


class InventedJudge:
    def preflight(self, rev):
        return {"language_revision": rev, "tools": {"all": "synthetic"}}

    def check(self, lang, src, inp, want):
        return ("pass", "") if src.strip() == "correct" else ("wrong_output", "synthetic mismatch")


class PipelineTests(unittest.TestCase):
    def test_cli_plan_run_resume_reconcile_tamper(self):
        cases = InventedCorpus()
        counts = itertools.count()
        provider_calls = 0

        def transport(path, body):
            nonlocal provider_calls
            self.assertNotIn("independent hidden sentinel", str(body))
            v = fake_transport(path, body)
            if path in ("/chat/completions", "/responses"):
                v["id"] = "synthetic-" + str(next(counts))
                provider_calls += 1
            return v

        def git(*args):
            if args[0] == "show":
                return b"toy reference"
            if args[0] == "status":
                return b""
            return b"synthetic harness"

        with tempfile.TemporaryDirectory() as root, contextlib.ExitStack() as ctx:
            root = Path(root)
            cases.root = root / "separate-corpus"
            c = config()
            c["params"]["repeats"] = 2
            c["judge_image"] = "sha256:" + "0" * 64
            cfg = root / "synthetic.json"
            cfg.write_text(json.dumps(c), "utf-8")
            att = root / "att"
            att.mkdir()
            for m in c["models"][1:]:
                (att / (m["id"] + ".json")).write_text(
                    json.dumps(
                        {
                            **m,
                            "serving_command": "test fixture",
                            "hardware": "none",
                            "template_sha256": "a" * 64,
                        }
                    ),
                    "utf-8",
                )
            # No OS fsync, Git, Docker, provider, private files, or persistent record escapes this test.
            ctx.enter_context(patch.object(run, "Corpus", return_value=cases))
            ctx.enter_context(patch.object(run, "git", side_effect=git))
            ctx.enter_context(patch.object(run, "Judge", return_value=InventedJudge()))
            ctx.enter_context(patch("os.fsync"))
            ctx.enter_context(
                patch.object(
                    run,
                    "Model",
                    side_effect=lambda cfg, params, **kwargs: Model(
                        cfg, params, transport=transport, **kwargs
                    ),
                )
            )
            ctx.enter_context(contextlib.redirect_stdout(io.StringIO()))
            common = ["--config", str(cfg), "--corpus", str(cases.root)]

            def call(args):
                with patch.object(sys, "argv", ["run.py", *args]):
                    run.main()

            call(["plan", *common])
            self.assertEqual(provider_calls, 0)
            out = root / "transcripts"
            args = [
                "run",
                *common,
                "--attestations",
                str(att),
                "--out",
                str(out),
                "--approved-ceiling",
                "999999",
            ]
            call(args)
            self.assertEqual(provider_calls, 600)
            call(args)
            self.assertEqual(provider_calls, 600)
            study, rows = report.read(out, cases)
            self.assertEqual(len(rows), 600)
            summary = report.summarize(rows, 20)
            self.assertIn("Paired ratios", report.markdown(study, summary))
            self.assertEqual(
                summary["arm0"]["all"]["languages"]["th"]["metrics"]["pass_budget"]["estimate"], 1
            )
            first = next((out / "wire").glob("*.jsonl"))
            records = first.read_text("utf-8").splitlines()
            highest = json.loads(records[-1])
            highest["body"]["id"] = "altered"
            records[-1] = json.dumps(highest)
            first.write_text("\n".join(records) + "\n", "utf-8")
            with self.assertRaisesRegex(ValueError, "native evidence"):
                report.read(out, cases)


if __name__ == "__main__":
    unittest.main()
