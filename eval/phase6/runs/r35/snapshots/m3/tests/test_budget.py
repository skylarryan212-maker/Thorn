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
EXTRA = os.path.join(ROOT, "fixtures", "extra.txt")
LIMITS = os.path.join(ROOT, "fixtures", "limits.txt")


def parse_f(lines):
    return parse_lines(lines, "f.txt")


def parse_l(lines):
    return parse_limits(lines, "l.txt")


def run_main(*args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = main(list(args))
    return status, out.getvalue(), err.getvalue()


def problem(*lines):
    try:
        parse_lines(list(lines), "f.txt")
    except BudgetError as e:
        return str(e)
    return None


def limits_problem(*lines):
    try:
        parse_limits(list(lines), "l.txt")
    except BudgetError as e:
        return str(e)
    return None


def table(*rows):
    """Report lines: name left-aligned in 20, a space, amount right-aligned in 10."""
    return [f"{name:<20} {amount:>10}" for name, amount in rows]


class ParseTest(unittest.TestCase):
    def test_valid(self):
        entries = parse_f([
            "# comment\n", "\n", "   \n",
            "2026-03-01 +2500.00 salary March pay\n",
            "  2026-03-01   -0.05   a-1  \n",
            "2099-12-31 9999999.99 x",
        ])
        self.assertEqual([e.cents for e in entries], [250000, -5, 999999999])
        self.assertEqual(entries[1].category, "a-1")

    def test_comment_first_field_only(self):
        self.assertEqual(parse_f(["#x\n", "   # y\n"]), [])
        self.assertEqual(problem("2026-01-01 +1.00 a #b"), None)
        self.assertEqual(problem("#"), None)

    def test_too_few_fields(self):
        self.assertEqual(problem("2026-01-01 +1.00"), "f.txt line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(problem("x"), "f.txt line 1: expected DATE AMOUNT CATEGORY")

    def test_bad_date(self):
        for d in ["2026-02-30", "1999-12-31", "2100-01-01", "2026-1-01", "26-01-01",
                  "2026/01/01", "2026-13-01", "2026-00-10", "2023-02-29",
                  "٢٠٢٦-٠١-٠١"]:
            self.assertEqual(problem(d + " +1.00 a"), "f.txt line 1: bad date", d)
        self.assertEqual(problem("2024-02-29 +1.00 a"), None)

    def test_bad_amount(self):
        for a in ["1", "1.0", "1.000", ".50", "+-1.00", "0.00", "+0.00", "-0.00",
                  "12345678.00", "abc", "1,00", "++1.00", "1.00-"]:
            self.assertEqual(problem("2026-01-01 " + a + " a"), "f.txt line 1: bad amount", a)

    def test_bad_category(self):
        for c in ["Food", "a_b", "a" * 21, "é", "a.b"]:
            self.assertEqual(problem("2026-01-01 +1.00 " + c), "f.txt line 1: bad category", c)
        self.assertEqual(problem("2026-01-01 +1.00 " + "a" * 20), None)

    def test_order(self):
        self.assertEqual(
            problem("2026-01-02 +1.00 a", "2026-01-02 +1.00 a", "2026-01-01 +1.00 a"),
            "f.txt line 3: out of date order")

    def test_check_order_and_first_error(self):
        self.assertEqual(problem("2026-01-02 +1.00 a", "bad 0 X"), "f.txt line 2: bad date")
        self.assertEqual(problem("2026-01-02 +1.00 a", "2026-01-01 0 X"), "f.txt line 2: bad amount")
        self.assertEqual(problem("2026-01-02 +1.00 a", "2026-01-01 +1.00 X"), "f.txt line 2: bad category")
        self.assertEqual(problem("", "# c", "2026-01-01 +1.00 a", "bad", "worse"),
                         "f.txt line 4: expected DATE AMOUNT CATEGORY")

    def test_crlf(self):
        self.assertEqual(len(parse_f(["2026-01-01 +1.00 a\r\n"])), 1)


class LimitsParseTest(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(
            parse_l(["# c\n", "\n", "  \n", "food 200.00 \n", "  a-1   0.01\r\n",
                          "x 9999999.99"]),
            {"food": 20000, "a-1": 1, "x": 999999999})

    def test_field_count(self):
        for line in ["food", "food 1.00 extra", "food 1.00 # c"]:
            self.assertEqual(limits_problem(line), "l.txt line 1: expected CATEGORY AMOUNT")

    def test_bad_category(self):
        for c in ["Food", "a_b", "a" * 21]:
            self.assertEqual(limits_problem(c + " 1.00"), "l.txt line 1: bad category")
        self.assertEqual(limits_problem("a" * 20 + " 1.00"), None)

    def test_bad_amount(self):
        for a in ["+1.00", "-1.00", "0.00", "1", "1.0", "1.000", ".50", "12345678.00", "x"]:
            self.assertEqual(limits_problem("a " + a), "l.txt line 1: bad amount", a)

    def test_duplicate_and_order(self):
        self.assertEqual(limits_problem("# x", "a 1.00", "b 1.00", "a 2.00"),
                         "l.txt line 4: duplicate category")
        self.assertEqual(limits_problem("a 1.00", "A 0.00"), "l.txt line 2: bad category")
        self.assertEqual(limits_problem("a 1.00", "a 0.00"), "l.txt line 2: bad amount")
        self.assertEqual(limits_problem("a 1.00", "a"), "l.txt line 2: expected CATEGORY AMOUNT")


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

    def test_summary_several_files(self):
        self.assertEqual(
            run_main("summary", FIXTURE, EXTRA),
            (0, "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n", ""))
        # the same file named twice counts twice
        self.assertEqual(run_main("summary", EXTRA, EXTRA)[1].splitlines()[0], "entries 6")

    def test_month(self):
        expected = (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n")
        self.assertEqual(run_main("month", "2026-03", FIXTURE), (0, expected, ""))

    def test_month_several_files(self):
        expected = (
            "rent                    -950.00\n"
            "food                    -279.30\n"
            "fun                      -40.00\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1207.70\n")
        self.assertEqual(run_main("month", "2026-03", FIXTURE, EXTRA), (0, expected, ""))
        self.assertEqual(run_main("month", "2026-03", EXTRA, FIXTURE), (0, expected, ""))

    def test_files_may_interleave_but_each_must_be_ordered(self):
        a = self.write("2026-05-01 +1.00 a\n2026-05-10 +1.00 a\n", "a.txt")
        b = self.write("2026-05-05 +1.00 b\n2026-05-20 +1.00 b\n", "b.txt")
        self.assertEqual(run_main("summary", a, b)[0], 0)
        self.assertEqual(run_main("summary", b, a)[0], 0)
        # not ordered across the end of one file and the start of the next
        c = self.write("2026-05-20 +1.00 a\n2026-05-01 +1.00 a\n", "c.txt")
        self.assertEqual(run_main("summary", a, c), (1, "", f"error: {c} line 2: out of date order\n"))

    def test_month_ties_and_empty(self):
        path = self.write("2026-05-01 +1.00 b\n2026-05-02 +1.00 a\n2026-05-03 -1.00 c\n"
                          "2026-05-04 +1.00 c\n")
        status, out, _ = run_main("month", "2026-05", path)
        self.assertEqual(status, 0)
        self.assertEqual(out.splitlines(), table(
            ("c", "0.00"), ("a", "1.00"), ("b", "1.00"), ("TOTAL", "2.00")))
        self.assertEqual(run_main("month", "2026-06", path),
                         (0, table(("TOTAL", "0.00"))[0] + "\n", ""))

    def test_check(self):
        self.assertEqual(run_main("check", LIMITS, "2026-03", FIXTURE),
                         (0, "food over by 54.20 (spent 254.20 of 200.00)\n", ""))
        self.assertEqual(run_main("check", LIMITS, "2026-04", FIXTURE),
                         (0, "within limits\n", ""))
        self.assertEqual(run_main("check", LIMITS, "2026-05", FIXTURE),
                         (0, "within limits\n", ""))

    def test_check_several_files(self):
        self.assertEqual(run_main("check", LIMITS, "2026-03", FIXTURE, EXTRA),
                         (0, "food over by 79.30 (spent 279.30 of 200.00)\n", ""))
        # fun is within its limit in each file for March and April separately
        limits = self.write_limits("fun 30.00\nfood 100.00\n")
        self.assertEqual(
            run_main("check", limits, "2026-03", FIXTURE, EXTRA),
            (0, "food over by 179.30 (spent 279.30 of 100.00)\n"
                "fun over by 10.00 (spent 40.00 of 30.00)\n", ""))

    def test_check_ordering_and_rules(self):
        path = self.write(
            "2026-05-01 +900.00 f refund\n"
            "2026-05-01 -30.00 b\n2026-05-02 -30.00 a\n2026-05-03 -50.00 c\n"
            "2026-05-04 -10.00 d\n2026-05-05 -10.00 nolimit\n2026-06-01 -99.00 d\n")
        limits = self.write_limits("a 10.00\nb 10.00\nc 10.00\nd 10.00\ne 5.00\nf 1.00\n")
        self.assertEqual(
            run_main("check", limits, "2026-05", path),
            (0, "c over by 40.00 (spent 50.00 of 10.00)\n"
                "a over by 20.00 (spent 30.00 of 10.00)\n"
                "b over by 20.00 (spent 30.00 of 10.00)\n", ""))

    def test_check_exact_and_income(self):
        path = self.write("2026-05-01 -10.00 a\n2026-05-02 +500.00 a\n2026-05-03 -0.01 b\n")
        limits = self.write_limits("a 10.00\nb 0.01\n")
        self.assertEqual(run_main("check", limits, "2026-05", path), (0, "within limits\n", ""))

    def test_check_errors(self):
        good = self.write("2026-01-01 -1.00 a\n")
        bad = self.write("2026-01-01 -1.00 A\n", "bad.txt")
        limits = self.write_limits("a 1.00\na 2.00\n")
        missing = os.path.join(self.dir.name, "nope.txt")
        # errors name the file as given, the limits file included
        self.assertEqual(run_main("check", limits, "2026-01", good),
                         (1, "", f"error: {limits} line 2: duplicate category\n"))
        # files are checked in the order named: limits file first, then budget files
        self.assertEqual(run_main("check", limits, "2026-01", bad),
                         (1, "", f"error: {limits} line 2: duplicate category\n"))
        self.assertEqual(run_main("check", limits, "2026-01", missing),
                         (1, "", f"error: {limits} line 2: duplicate category\n"))
        ok = self.write_limits("a 1.00\n")
        self.assertEqual(run_main("check", ok, "2026-01", bad, missing),
                         (1, "", f"error: {bad} line 1: bad category\n"))
        self.assertEqual(run_main("check", ok, "2026-01", good, missing, bad),
                         (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(run_main("check", missing, "2026-01", bad),
                         (1, "", f"error: cannot read {missing}\n"))
        # arguments are checked before any file is read
        self.assertEqual(run_main("check", missing, "2026-13", missing),
                         (1, "", USAGE + "\n"))

    def test_file_error_names_file_as_given(self):
        path = self.write("2026-01-01 +1.00 a\n2026-01-01 +1.00 B\n")
        for args in (("summary", path), ("month", "2026-01", path)):
            self.assertEqual(run_main(*args), (1, "", f"error: {path} line 2: bad category\n"))
        # a relative path is reported as given
        status, out, err = run_main("summary", os.path.relpath(path))
        self.assertEqual(err, f"error: {os.path.relpath(path)} line 2: bad category\n")

    def test_first_error_in_order_named(self):
        bad1 = self.write("2026-01-01 +1.00 a\nx\n", "bad1.txt")
        bad2 = self.write("2026-01-01 +1.00 A\n", "bad2.txt")
        missing = os.path.join(self.dir.name, "nope.txt")
        self.assertEqual(run_main("summary", FIXTURE, bad1, bad2),
                         (1, "", f"error: {bad1} line 2: expected DATE AMOUNT CATEGORY\n"))
        self.assertEqual(run_main("summary", FIXTURE, bad2, bad1),
                         (1, "", f"error: {bad2} line 1: bad category\n"))
        self.assertEqual(run_main("month", "2026-03", missing, bad1),
                         (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(run_main("month", "2026-03", bad1, missing),
                         (1, "", f"error: {bad1} line 2: expected DATE AMOUNT CATEGORY\n"))

    def test_cannot_read(self):
        missing = os.path.join(self.dir.name, "missing.txt")
        self.assertEqual(run_main("summary", missing), (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(run_main("summary", FIXTURE, missing),
                         (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(run_main("summary", self.dir.name),
                         (1, "", f"error: cannot read {self.dir.name}\n"))
        bad = os.path.join(self.dir.name, "bin.txt")
        with open(bad, "wb") as f:
            f.write(b"\xff\xfe\x00")
        self.assertEqual(run_main("month", "2026-01", bad),
                         (1, "", f"error: cannot read {bad}\n"))

    def test_usage(self):
        bad_args = [(), ("summary",), ("hello", FIXTURE), ("hello",),
                    ("month",), ("month", "2026-03"), ("month", FIXTURE),
                    ("month", "2026-3", FIXTURE), ("month", "1999-12", FIXTURE),
                    ("month", "2100-01", FIXTURE), ("month", "2026-13", FIXTURE),
                    ("month", "2026-00", FIXTURE), ("month", "2026-03-01", FIXTURE),
                    ("month", "2026-13", "missing.txt"),
                    ("month", FIXTURE, "2026-03"),
                    ("check",), ("check", LIMITS), ("check", LIMITS, "2026-03"),
                    ("check", LIMITS, "2026-3", FIXTURE),
                    ("check", LIMITS, "2100-01", FIXTURE, EXTRA),
                    ("check", FIXTURE, LIMITS, "2026-03")]
        for args in bad_args:
            status, out, err = run_main(*args)
            self.assertEqual((status, out, err), (1, "", USAGE + "\n"), args)

    def test_usage_text(self):
        self.assertEqual(
            USAGE, "usage: budget summary FILE... | budget month YYYY-MM FILE..."
                   " | budget check LIMITS YYYY-MM FILE...")
        self.assertEqual(run_main("bogus"), (1, "", USAGE + "\n"))

    def test_subprocess(self):
        def run(*args):
            return subprocess.run([sys.executable, "-m", "budget", *args], cwd=ROOT,
                                  capture_output=True, text=True)
        p = run("summary", FIXTURE, EXTRA)
        self.assertEqual(p.returncode, 0)
        self.assertTrue(p.stdout.startswith("entries 12"))
        p = run("check", LIMITS, "2026-03", FIXTURE, EXTRA)
        self.assertEqual(p.returncode, 0)
        self.assertEqual(p.stdout.strip(), "food over by 79.30 (spent 279.30 of 200.00)")
        p = run()
        self.assertEqual((p.returncode, p.stdout), (1, ""))
        self.assertIn("usage: budget summary FILE...", p.stderr)


if __name__ == "__main__":
    unittest.main()
