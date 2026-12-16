"""Small regressions for the benchmark itself (run after installing bench/requirements.txt)."""
import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
import zipfile
from dataclasses import replace
from pathlib import Path
from unittest.mock import patch

import compare
import prepare_large
import run

sys.path.insert(0, str(Path(__file__).resolve().parent / "tokens"))


class BenchmarkTests(unittest.TestCase):
    def jelly(self, task, data):
        path, = run.tasks([task])
        result = run.execute(run.LANGS["jelly"], path, path, data)
        self.assertTrue(result.ok, result.detail)
        return run.normalise(result.stdout)

    def test_jelly_text_over_windows_command_line_limit(self):
        self.assertEqual(self.jelly("03", "red blue\n" * 4000), ("blue red\n" * 4000).rstrip())

    def test_jelly_numeric_fixture(self):
        self.assertEqual(self.jelly("01", "5\n"), "1\n2\nFizz\n4\nBuzz")

    def test_jelly_exact_rank_before_decimal_display(self):
        # Both averages display 63.00, but b's is slightly larger (1/201 vs 1/251).
        data = "a,z,63\n" * 250 + "a,z,64\n" + "b,z,63\n" * 200 + "b,z,64\n"
        self.assertEqual(self.jelly("17", data), "b 63.00\na 63.00\n---\nz a 64")

    def test_native_build_never_reuses_binaries_after_toolchain_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            task = root / "example"
            task.mkdir()
            source = task / "sol.cpp"
            source.write_text("fixture", encoding="utf-8")
            compiler = root / "compiler.py"
            compiler_code = (
                "from pathlib import Path; import sys; "
                "Path(sys.argv[1]).write_text(sys.argv[2] + %r, encoding='utf-8')"
            )
            compiler.write_text(compiler_code % "-one", encoding="utf-8")
            lang = run.Lang("cpp", source.name, (sys.executable, str(compiler), "{out}", "-O2"), ("{out}",))
            binary, err = run.build(lang, task)
            self.assertIsNotNone(binary, err)
            self.assertEqual(binary.read_text(encoding="utf-8"), "-O2-one")
            lang = replace(lang, build=(*lang.build[:-1], "-O0"))
            binary, err = run.build(lang, task)
            self.assertIsNotNone(binary, err)
            with self.subTest(change="optimization flags"):
                self.assertEqual(binary.read_text(encoding="utf-8"), "-O0-one")
            compiler.write_text(compiler_code % "-two", encoding="utf-8")
            binary, err = run.build(lang, task)
            self.assertIsNotNone(binary, err)
            with self.subTest(change="compiler replaced at the same path"):
                self.assertEqual(binary.read_text(encoding="utf-8"), "-O0-two")
            missing = replace(lang, build=(str(root / "missing-compiler"), *lang.build[1:]))
            with self.subTest(change="missing compiler"):
                binary, err = run.build(missing, task)
                self.assertIsNone(binary)
                self.assertIn("missing-compiler", err)

    def test_thorn_benchmark_ignores_preexisting_backend_cache(self):
        with tempfile.TemporaryDirectory() as tmp:
            task = Path(tmp)
            (task / "sol.th").touch()
            cache = task / "old-cache"
            cache.mkdir()
            (cache / "observation").write_text("old-toolchain", encoding="utf-8")
            # Stand in for `thorn build`: use the C artifact in THORN_CACHE if present.
            script = (
                "import os, sys; from pathlib import Path; "
                "obs = Path(os.environ['THORN_CACHE']) / 'observation'; "
                "Path(sys.argv[1]).write_text("
                "obs.read_text(encoding='utf-8') if obs.exists() else 'current-toolchain', encoding='utf-8')"
            )
            lang = run.Lang("th", "sol.th", (sys.executable, "-c", script, "{out}"), ("{out}",))
            with patch.dict(os.environ, {"THORN_CACHE": str(cache)}):
                binary, err = run.build(lang, task)
            self.assertIsNotNone(binary, err)
            self.assertEqual(binary.read_text(encoding="utf-8"), "current-toolchain")

    def test_token_source_normalization(self):
        import report
        self.assertEqual(report.source_text("a\r\n b\r\n\r\n"), "a\n b\n")
        self.assertNotEqual(report.source_text("a "), report.source_text("a"))
        self.assertEqual(report.source_text("a\r\n"), report.source_text("a"))

    def test_minified_control_uses_benchmark_output_rule(self):
        import report
        for text in ("a \t\r\nb \r\n\r\n", "a\n\n b\n", "", "a\x0bb\n"):
            self.assertEqual(report.compare_output(text.encode()), run.normalise(text.replace("\r\n", "\n")))


class BenchmarkInventory(unittest.TestCase):
    def test_default_discovery_and_legacy_subset(self):
        self.assertEqual([int(p.name.split("-")[0]) for p in run.tasks(None)], list(range(1, 42)))
        self.assertEqual([int(p.name.split("-")[0]) for p in run.tasks(None, phase1_only=True)],
                         list(range(1, 23)))
        with self.assertRaisesRegex(SystemExit, "no matching benchmark task"):
            run.tasks(["39"], phase1_only=True)

    def test_secondary_discovery_rejects_missing_and_duplicate_ids(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(run, "TASKS", Path(tmp)):
            for i in range(1, 23):
                task = Path(tmp) / f"{i:02d}-fixture"
                task.mkdir()
                if i != 22:
                    (task / "sol.th").touch()
            with self.assertRaisesRegex(SystemExit, "exactly one benchmark solution"):
                run.tasks(None, phase1_only=True)
            (Path(tmp) / "22-fixture/sol.th").touch()
            duplicate = Path(tmp) / "22-duplicate"
            duplicate.mkdir()
            (duplicate / "sol.th").touch()
            with self.assertRaisesRegex(SystemExit, "exactly one benchmark solution"):
                run.tasks(None, phase1_only=True)

    def test_old_timing_helper_requires_an_explicit_historical_request(self):
        with patch.object(sys, "argv", ["measure.py"]), patch("sys.stderr", new_callable=io.StringIO) as err:
            with self.assertRaises(SystemExit) as exit_code:
                compare.measure.main()
        self.assertEqual(exit_code.exception.code, 2)
        self.assertIn("target/release/scorecard (all 41 tasks", err.getvalue())
        self.assertIn("--phase1", err.getvalue())

    def test_feature_filter_does_not_load_unrelated_fixtures(self):
        with patch.object(run, "tasks", return_value=[run.EXPANSION_TASKS / "39-message-index"]):
            selected = compare.programs(None, False, ["wrapping"], set(), False)
        self.assertEqual([p[0] for p in selected], ["feature/wrapping"])



class WorktreeFixtures(unittest.TestCase):
    """Offline CLI checks using two real generators and tiny stand-in outputs."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve()
        self.src, self.dst = root / "source tree", root / "destination"
        self.files = {
            "bench/tasks/01-fizzbuzz/tests/3.in": b"100000\n",
            "bench/tasks/01-fizzbuzz/tests/3.out": b"one\n",
            "bench/tasks/02-primes/tests/3.in": b"5000000\n",
            "bench/tasks/02-primes/tests/3.out": b"two\n",
        }
        self.archive = root / "outputs.zip"
        with zipfile.ZipFile(self.archive, "w") as z:
            for name, data in self.files.items():
                for worktree in (self.src, self.dst):
                    (worktree / name).parent.mkdir(parents=True, exist_ok=True)
                if name.endswith(".out"):
                    z.writestr(name, data)
                    (self.src / name).write_bytes(data)
        manifest = self.dst / "bench/large-fixtures.json"
        manifest.write_text(json.dumps({
            "schema": 1,
            "archive_sha256": hashlib.sha256(self.archive.read_bytes()).hexdigest(),
            "files": {name: hashlib.sha256(data).hexdigest() for name, data in self.files.items()},
        }), encoding="utf-8")
        roots = patch.multiple(prepare_large, ROOT=self.dst, TASKS=self.dst / "bench/tasks",
                               MANIFEST=manifest)
        roots.start()
        self.addCleanup(roots.stop)
        offline = patch("urllib.request.urlopen", side_effect=AssertionError("network access"))
        offline.start()
        self.addCleanup(offline.stop)
        expansion = patch.object(prepare_large.subprocess, "run")
        self.expansion = expansion.start()
        self.addCleanup(expansion.stop)

    def cli(self, *args, failure=None):
        self.expansion.reset_mock()
        with patch.object(sys, "argv", ["prepare_large.py", *map(str, args)]), \
                patch("sys.stdout", new_callable=io.StringIO) as out, \
                patch("sys.stderr", new_callable=io.StringIO) as err:
            if failure is None:
                prepare_large.main()
                self.assertEqual(out.getvalue(), "Verified 4 large benchmark files.\n")
                self.assertEqual(self.contents(), self.files)
                self.expansion.assert_called_once_with(
                    [sys.executable, "-B", self.dst / "bench/tasks-extended/fixtures.py", "--prepare"],
                    cwd=self.dst, check=True,
                )
            else:
                before = self.contents()
                with self.assertRaises(SystemExit) as exit_code:
                    prepare_large.main()
                self.assertNotEqual(exit_code.exception.code, 0)
                self.assertIn(failure, err.getvalue())
                self.assertEqual(self.contents(), before)
                self.expansion.assert_not_called()

    def contents(self):
        return {name: (self.dst / name).read_bytes() for name in self.files
                if (self.dst / name).is_file()}

    def test_only_outputs_are_reused_and_repeating_is_a_no_op(self):
        stale = self.src / "bench/tasks/01-fizzbuzz/tests/3.in"
        stale.write_bytes(b"not a generated input")
        self.cli("--from-worktree", self.src)
        for name in self.files:
            os.utime(self.dst / name, (1000000000, 1000000000))
            if name.endswith(".out"):
                self.assertFalse((self.dst / name).samefile(self.src / name))
        self.cli("--from-worktree", self.src)
        self.assertEqual(stale.read_bytes(), b"not a generated input")
        for name in self.files:
            self.assertEqual((self.dst / name).stat().st_mtime, 1000000000)

    def test_validation_precedes_any_write(self):
        name = "bench/tasks/02-primes/tests/3.out"
        (self.src / name).unlink()
        self.cli("--from-worktree", self.src, failure="3.out")
        (self.src / name).write_bytes(b"wrong")
        self.cli("--from-worktree", self.src, failure="checksum")
        (self.src / name).write_bytes(self.files[name])
        with patch.dict(prepare_large.GENERATORS, g02=lambda *_: "wrong"):
            self.cli("--from-worktree", self.src, failure="checksum")
        (self.dst / name).write_bytes(b"keep this")
        self.cli("--from-worktree", self.src, failure="refusing to overwrite")

    def test_incomplete_destination_does_not_write_other_tasks(self):
        directory = self.dst / "bench/tasks/02-primes/tests"
        directory.rmdir()
        self.cli("--from-worktree", self.src, failure="fixture directory")
        directory.touch()
        self.cli("--from-worktree", self.src, failure="fixture directory")

    def test_select_one_distinct_source(self):
        self.cli("--from-worktree", self.dst, failure="different source")
        self.cli("--from-worktree", self.src, "--archive", self.archive, failure="--archive")

    def test_worktree_refuses_linked_fixtures(self):
        name = "bench/tasks/02-primes/tests/3.out"
        output = self.src / name
        try:
            (self.dst / name).symlink_to(output)
        except OSError as error:
            self.skipTest(f"cannot create a test symlink: {error}")
        self.cli("--from-worktree", self.src, failure="linked fixture")
        (self.dst / name).unlink()
        saved = output.rename(self.src / "saved.out")
        output.symlink_to(saved)
        self.cli("--from-worktree", self.src, failure="linked fixture")

    def test_archive_and_download_still_require_the_pinned_zip(self):
        self.cli("--archive", self.archive)
        with patch("urllib.request.urlopen", return_value=io.BytesIO(self.archive.read_bytes())) as get:
            self.cli()
            get.assert_called_once_with(prepare_large.URL, timeout=60)
        self.archive.write_bytes(b"wrong archive")
        self.cli("--archive", self.archive, failure="checksum")


if __name__ == "__main__":
    unittest.main()
