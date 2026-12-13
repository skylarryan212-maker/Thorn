import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest

from budget.cli import USAGE, main
from budget.parse import BudgetError, parse_lines
from budget.report import format_amount

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURE = os.path.join(ROOT, "fixtures", "budget.txt")


def run_main(*args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = main(list(args))
    return status, out.getvalue(), err.getvalue()


def problem(*lines):
    with_error = None
    try:
        parse_lines(list(lines))
    except BudgetError as e:
        with_error = str(e)
    return with_error


class ParseTest(unittest.TestCase):
    def test_valid(self):
        entries = parse_lines([
            "# comment\n", "\n", "   \n",
            "2026-03-01 +2500.00 salary March pay\n",
            "  2026-03-01   -0.05   a-1  \n",
            "2099-12-31 9999999.99 x",
        ])
        self.assertEqual([e.cents for e in entries], [250000, -5, 999999999])
        self.assertEqual(entries[1].category, "a-1")

    def test_comment_first_field_only(self):
        self.assertEqual(parse_lines(["#x\n", "   # y\n"]), [])
        self.assertEqual(problem("2026-01-01 +1.00 a #b"), None)
        self.assertEqual(problem("#"), None)

    def test_too_few_fields(self):
        self.assertEqual(problem("2026-01-01 +1.00"), "line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(problem("x"), "line 1: expected DATE AMOUNT CATEGORY")

    def test_bad_date(self):
        for d in ["2026-02-30", "1999-12-31", "2100-01-01", "2026-1-01", "26-01-01",
                  "2026/01/01", "2026-13-01", "2026-00-10", "2023-02-29", "٢٠٢٦-٠١-٠١"]:
            self.assertEqual(problem(d + " +1.00 a"), "line 1: bad date", d)
        self.assertEqual(problem("2024-02-29 +1.00 a"), None)

    def test_bad_amount(self):
        for a in ["1", "1.0", "1.000", ".50", "+-1.00", "0.00", "+0.00", "-0.00",
                  "12345678.00", "abc", "1,00", "++1.00", "1.00-"]:
            self.assertEqual(problem("2026-01-01 " + a + " a"), "line 1: bad amount", a)

    def test_bad_category(self):
        for c in ["Food", "a_b", "a" * 21, "é", "a.b"]:
            self.assertEqual(problem("2026-01-01 +1.00 " + c), "line 1: bad category", c)
        self.assertEqual(problem("2026-01-01 +1.00 " + "a" * 20), None)

    def test_order(self):
        self.assertEqual(
            problem("2026-01-02 +1.00 a", "2026-01-02 +1.00 a", "2026-01-01 +1.00 a"),
            "line 3: out of date order")

    def test_check_order_and_first_error(self):
        self.assertEqual(problem("2026-01-02 +1.00 a", "bad 0 X"), "line 2: bad date")
        self.assertEqual(problem("2026-01-02 +1.00 a", "2026-01-01 0 X"), "line 2: bad amount")
        self.assertEqual(problem("2026-01-02 +1.00 a", "2026-01-01 +1.00 X"), "line 2: bad category")
        self.assertEqual(problem("", "# c", "2026-01-01 +1.00 a", "bad", "worse"),
                         "line 4: expected DATE AMOUNT CATEGORY")

    def test_crlf(self):
        self.assertEqual(len(parse_lines(["2026-01-01 +1.00 a\r\n"])), 1)


class FormatTest(unittest.TestCase):
    def test_format(self):
        self.assertEqual(format_amount(0), "0.00")
        self.assertEqual(format_amount(5), "0.05")
        self.assertEqual(format_amount(-5), "-0.05")
        self.assertEqual(format_amount(-123456), "-1234.56")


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
            run_main("summary", FIXTURE),
            (0, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n", ""))

    def test_summary_empty_and_negative_balance(self):
        self.assertEqual(
            run_main("summary", self.write("# nothing\n")),
            (0, "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n", ""))
        path = self.write("2026-01-01 -10.00 a\n")
        self.assertEqual(
            run_main("summary", path),
            (0, "entries 1\nincome 0.00\nspending 10.00\nbalance -10.00\n", ""))

    def test_month(self):
        expected = (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n")
        self.assertEqual(run_main("month", FIXTURE, "2026-03"), (0, expected, ""))

    def test_month_ties_and_empty(self):
        path = self.write("2026-05-01 +1.00 b\n2026-05-02 +1.00 a\n2026-05-03 -1.00 c\n"
                          "2026-05-04 +1.00 c\n")
        status, out, _ = run_main("month", path, "2026-05")
        self.assertEqual(status, 0)
        self.assertEqual(out.splitlines(), [
            "c                          0.00",
            "a                          1.00",
            "b                          1.00",
            "TOTAL                      2.00"])
        self.assertEqual(run_main("month", path, "2026-06"),
                         (0, "TOTAL                      0.00\n", ""))

    def test_file_error(self):
        path = self.write("2026-01-01 +1.00 a\n2026-01-01 +1.00 B\n")
        for args in (("summary", path), ("month", path, "2026-01")):
            self.assertEqual(run_main(*args), (1, "", "error: line 2: bad category\n"))

    def test_cannot_read(self):
        missing = os.path.join(self.dir.name, "missing.txt")
        self.assertEqual(run_main("summary", missing), (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(run_main("summary", self.dir.name),
                         (1, "", f"error: cannot read {self.dir.name}\n"))
        bad = os.path.join(self.dir.name, "bin.txt")
        with open(bad, "wb") as f:
            f.write(b"\xff\xfe\x00")
        self.assertEqual(run_main("month", bad, "2026-01"),
                         (1, "", f"error: cannot read {bad}\n"))

    def test_usage(self):
        bad_args = [(), ("summary",), ("summary", FIXTURE, "x"), ("month", FIXTURE),
                    ("month", FIXTURE, "2026-3"), ("month", FIXTURE, "1999-12"),
                    ("month", FIXTURE, "2100-01"), ("month", FIXTURE, "2026-13"),
                    ("month", FIXTURE, "2026-00"), ("month", FIXTURE, "2026-03-01"),
                    ("month", "missing.txt", "2026-13"), ("hello", FIXTURE),
                    ("month", FIXTURE, "2026-03", "x")]
        for args in bad_args:
            status, out, err = run_main(*args)
            self.assertEqual((status, out), (1, ""), args)
            self.assertIn(USAGE, err)

    def test_subprocess(self):
        p = subprocess.run([sys.executable, "-m", "budget", "summary", FIXTURE],
                           cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0)
        self.assertTrue(p.stdout.startswith("entries 9\n"))
        p = subprocess.run([sys.executable, "-m", "budget"], cwd=ROOT,
                           capture_output=True, text=True)
        self.assertEqual((p.returncode, p.stdout), (1, ""))
        self.assertIn("usage: budget summary FILE", p.stderr)


if __name__ == "__main__":
    unittest.main()
