"""Small regressions for the benchmark itself (run after installing bench/requirements.txt)."""
import sys
import unittest
from pathlib import Path

import run

sys.path.insert(0, str(Path(__file__).resolve().parent / "tokens"))
import report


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

    def test_token_source_normalization(self):
        self.assertEqual(report.source_text("a\r\n b\r\n\r\n"), "a\n b\n")
        self.assertNotEqual(report.source_text("a "), report.source_text("a"))
        self.assertEqual(report.source_text("a\r\n"), report.source_text("a"))

    def test_minified_control_uses_benchmark_output_rule(self):
        for text in ("a \t\r\nb \r\n\r\n", "a\n\n b\n", "", "a\x0bb\n"):
            self.assertEqual(report.compare_output(text.encode()), run.normalise(text.replace("\r\n", "\n")))


if __name__ == "__main__":
    unittest.main()
