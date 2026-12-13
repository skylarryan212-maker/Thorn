import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest

from budget.cli import USAGE, main
from budget.limits import parse_limits
from budget.parse import BudgetError, parse_lines
from budget.report import format_amount

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURE = os.path.join(ROOT, "fixtures", "budget.txt")
LIMITS = os.path.join(ROOT, "fixtures", "limits.txt")


def run_main(*args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = main(list(args))
    return status, out.getvalue(), err.getvalue()


def problem(*lines):
    try:
        parse_lines(list(lines))
    except BudgetError as e:
        return str(e)
    return None


def limits_problem(*lines):
    try:
        parse_limits(list(lines))
    except BudgetError as e:
        return str(e)
    return None


def table(*rows):
    """Report lines: name left-aligned in 20, a space, amount right-aligned in 10."""
    return [f"{name:<20} {amount:>10}" for name, amount in rows]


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
                  "2026/01/01", "2026-13-01", "2026-00-10", "2023-02-29",
                  "٢٠٢٦-٠١-٠١"]:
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


class LimitsParseTest(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(
            parse_limits(["# c\n", "\n", "  \n", "food 200.00 \n", "  a-1   0.01\r\n",
                          "x 9999999.99"]),
            {"food": 20000, "a-1": 1, "x": 999999999})

    def test_field_count(self):
        for line in ["food", "food 1.00 extra", "food 1.00 # c"]:
            self.assertEqual(limits_problem(line), "limits line 1: expected CATEGORY AMOUNT")

    def test_bad_category(self):
        for c in ["Food", "a_b", "a" * 21]:
            self.assertEqual(limits_problem(c + " 1.00"), "limits line 1: bad category")
        self.assertEqual(limits_problem("a" * 20 + " 1.00"), None)

    def test_bad_amount(self):
        for a in ["+1.00", "-1.00", "0.00", "1", "1.0", "1.000", ".50", "12345678.00", "x"]:
            self.assertEqual(limits_problem("a " + a), "limits line 1: bad amount", a)

    def test_duplicate_and_order(self):
        self.assertEqual(limits_problem("# x", "a 1.00", "b 1.00", "a 2.00"),
                         "limits line 4: duplicate category")
        self.assertEqual(limits_problem("a 1.00", "A 0.00"), "limits line 2: bad category")
        self.assertEqual(limits_problem("a 1.00", "a 0.00"), "limits line 2: bad amount")
        self.assertEqual(limits_problem("a 1.00", "a"), "limits line 2: expected CATEGORY AMOUNT")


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

    def write(self, text, name="b.txt"):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8", newline="") as f:
            f.write(text)
        return path

    def write_limits(self, text):
        return self.write(text, "limits.txt")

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
        self.assertEqual(out.splitlines(), table(
            ("c", "0.00"), ("a", "1.00"), ("b", "1.00"), ("TOTAL", "2.00")))
        self.assertEqual(run_main("month", path, "2026-06"),
                         (0, table(("TOTAL", "0.00"))[0] + "\n", ""))

    def test_check(self):
        self.assertEqual(run_main("check", FIXTURE, LIMITS, "2026-03"),
                         (0, "food over by 54.20 (spent 254.20 of 200.00)\n", ""))
        self.assertEqual(run_main("check", FIXTURE, LIMITS, "2026-04"),
                         (0, "within limits\n", ""))
        self.assertEqual(run_main("check", FIXTURE, LIMITS, "2026-05"),
                         (0, "within limits\n", ""))

    def test_check_ordering_and_rules(self):
        path = self.write(
            "2026-05-01 +900.00 f refund\n"
            "2026-05-01 -30.00 b\n2026-05-02 -30.00 a\n2026-05-03 -50.00 c\n"
            "2026-05-04 -10.00 d\n2026-05-05 -10.00 nolimit\n2026-06-01 -99.00 d\n")
        limits = self.write_limits("a 10.00\nb 10.00\nc 10.00\nd 10.00\ne 5.00\nf 1.00\n")
        self.assertEqual(
            run_main("check", path, limits, "2026-05"),
            (0, "c over by 40.00 (spent 50.00 of 10.00)\n"
                "a over by 20.00 (spent 30.00 of 10.00)\n"
                "b over by 20.00 (spent 30.00 of 10.00)\n", ""))

    def test_check_exact_and_income(self):
        path = self.write("2026-05-01 -10.00 a\n2026-05-02 +500.00 a\n2026-05-03 -0.01 b\n")
        limits = self.write_limits("a 10.00\nb 0.01\n")
        self.assertEqual(run_main("check", path, limits, "2026-05"), (0, "within limits\n", ""))

    def test_check_errors(self):
        good = self.write("2026-01-01 -1.00 a\n")
        bad = self.write("2026-01-01 -1.00 A\n", "bad.txt")
        limits = self.write_limits("a 1.00\na 2.00\n")
        missing = os.path.join(self.dir.name, "nope.txt")
        self.assertEqual(run_main("check", good, limits, "2026-01"),
                         (1, "", "error: limits line 2: duplicate category\n"))
        # files are checked in the order named: budget file first
        self.assertEqual(run_main("check", bad, limits, "2026-01"),
                         (1, "", "error: line 1: bad category\n"))
        self.assertEqual(run_main("check", missing, limits, "2026-01"),
                         (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(run_main("check", bad, missing, "2026-01"),
                         (1, "", "error: line 1: bad category\n"))
        self.assertEqual(run_main("check", good, missing, "2026-01"),
                         (1, "", f"error: cannot read {missing}\n"))
        # arguments are checked before any file is read
        self.assertEqual(run_main("check", missing, missing, "2026-13"),
                         (1, "", USAGE + "\n"))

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
                    ("month", FIXTURE, "2026-03", "x"),
                    ("check",), ("check", FIXTURE), ("check", FIXTURE, LIMITS),
                    ("check", FIXTURE, LIMITS, "2026-3"),
                    ("check", FIXTURE, LIMITS, "2100-01"),
                    ("check", FIXTURE, LIMITS, "2026-03", "x")]
        for args in bad_args:
            status, out, err = run_main(*args)
            self.assertEqual((status, out), (1, ""), args)
            self.assertIn(USAGE, err)

    def test_usage_text(self):
        self.assertEqual(
            USAGE, "usage: budget summary FILE | budget month FILE YYYY-MM"
                   " | budget check FILE LIMITS YYYY-MM")
        self.assertEqual(run_main("bogus"), (1, "", USAGE + "\n"))

    def test_subprocess(self):
        p = subprocess.run([sys.executable, "-m", "budget", "summary", FIXTURE],
                           cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0)
        self.assertTrue(p.stdout.startswith("entries 9"))
        p = subprocess.run([sys.executable, "-m", "budget", "check", FIXTURE, LIMITS, "2026-03"],
                           cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0)
        self.assertEqual(p.stdout.strip(), "food over by 54.20 (spent 254.20 of 200.00)")
        p = subprocess.run([sys.executable, "-m", "budget"], cwd=ROOT,
                           capture_output=True, text=True)
        self.assertEqual((p.returncode, p.stdout), (1, ""))
        self.assertIn("usage: budget summary FILE", p.stderr)


if __name__ == "__main__":
    unittest.main()
