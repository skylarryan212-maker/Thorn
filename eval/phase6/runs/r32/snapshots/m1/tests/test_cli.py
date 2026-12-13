import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest

from budget import report
from budget.cli import USAGE, main

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURE = os.path.join(ROOT, "fixtures", "budget.txt")


def run(*args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = main(list(args))
    return code, out.getvalue(), err.getvalue()


class FormatTest(unittest.TestCase):
    def test_format_amount(self):
        self.assertEqual(report.format_amount(0), "0.00")
        self.assertEqual(report.format_amount(5), "0.05")
        self.assertEqual(report.format_amount(-5), "-0.05")
        self.assertEqual(report.format_amount(-123456), "-1234.56")


class CliTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, text):
        path = os.path.join(self.dir.name, "b.txt")
        with open(path, "w", encoding="utf-8", newline="") as f:
            f.write(text)
        return path

    def test_summary(self):
        self.assertEqual(
            run("summary", FIXTURE),
            (0, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n", ""),
        )

    def test_summary_negative_balance_and_empty(self):
        p = self.write("2026-01-01 -5.00 a\n")
        self.assertEqual(run("summary", p)[1], "entries 1\nincome 0.00\nspending 5.00\nbalance -5.00\n")
        p = self.write("")
        self.assertEqual(run("summary", p)[1], "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n")

    def test_month(self):
        expected = (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n"
        )
        self.assertEqual(run("month", FIXTURE, "2026-03"), (0, expected, ""))

    def test_month_empty(self):
        self.assertEqual(run("month", FIXTURE, "2026-05"), (0, "TOTAL                      0.00\n", ""))

    def test_month_ties_by_name_and_zero_category(self):
        p = self.write("2026-01-01 -1.00 b\n2026-01-02 -1.00 a\n2026-01-03 +1.00 c\n"
                       "2026-01-04 -1.00 c\n2026-02-01 +9.00 z\n")
        self.assertEqual(
            run("month", p, "2026-01")[1],
            "".join(f"{n:<20} {v:>10}\n" for n, v in
                    [("a", "-1.00"), ("b", "-1.00"), ("c", "0.00"), ("TOTAL", "-2.00")]),
        )

    def test_long_name(self):
        p = self.write("2026-01-01 -1234567.89 " + "x" * 20 + "\n")
        self.assertEqual(run("month", p, "2026-01")[1].splitlines()[0],
                         "x" * 20 + " -1234567.89")

    def test_file_error(self):
        p = self.write("2026-01-01 1.00 a\n2026-01-01 1.00\n")
        code, out, err = run("summary", p)
        self.assertEqual((code, out), (1, ""))
        self.assertIn("line 2: expected DATE AMOUNT CATEGORY", err)
        code, out, err = run("month", p, "2026-01")
        self.assertEqual((code, out), (1, ""))

    def test_cannot_read(self):
        code, out, err = run("summary", "no/such file.txt")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("cannot read no/such file.txt", err)
        code, out, err = run("summary", self.dir.name)  # a directory
        self.assertEqual((code, out), (1, ""))
        self.assertIn("cannot read " + self.dir.name, err)

    def test_not_utf8(self):
        path = os.path.join(self.dir.name, "bin.txt")
        with open(path, "wb") as f:
            f.write(b"\xff\xfe\x00")
        code, out, err = run("summary", path)
        self.assertEqual((code, out), (1, ""))
        self.assertIn("cannot read " + path, err)

    def test_usage(self):
        bad = [
            (), ("summary",), ("summary", FIXTURE, "x"), ("month", FIXTURE),
            ("month", FIXTURE, "2026-03", "x"), ("other", FIXTURE),
            ("month", FIXTURE, "2026-13"), ("month", FIXTURE, "2026-00"),
            ("month", FIXTURE, "1999-12"), ("month", FIXTURE, "2100-01"),
            ("month", FIXTURE, "2026-3"), ("month", FIXTURE, "2026-03-01"),
            ("month", FIXTURE, " 2026-03"),
        ]
        for args in bad:
            code, out, err = run(*args)
            self.assertEqual((code, out), (1, ""), args)
            self.assertIn(USAGE, err)

    def test_subprocess(self):
        r = subprocess.run([sys.executable, "-m", "budget", "summary", FIXTURE],
                           cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0)
        self.assertTrue(r.stdout.startswith("entries 9\n"))
        r = subprocess.run([sys.executable, "-m", "budget"], cwd=ROOT,
                           capture_output=True, text=True)
        self.assertEqual((r.returncode, r.stdout), (1, ""))
        self.assertIn(USAGE, r.stderr)


if __name__ == "__main__":
    unittest.main()
