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
LIMITS = os.path.join(ROOT, "fixtures", "limits.txt")
EXTRA = os.path.join(ROOT, "fixtures", "extra.txt")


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
        self.assertEqual(run("month", "2026-03", FIXTURE), (0, expected, ""))

    def test_month_empty(self):
        self.assertEqual(run("month", "2026-05", FIXTURE), (0, "TOTAL                      0.00\n", ""))

    def test_month_ties_by_name_and_zero_category(self):
        p = self.write("2026-01-01 -1.00 b\n2026-01-02 -1.00 a\n2026-01-03 +1.00 c\n"
                       "2026-01-04 -1.00 c\n2026-02-01 +9.00 z\n")
        self.assertEqual(
            run("month", "2026-01", p)[1],
            "".join(f"{n:<20} {v:>10}\n" for n, v in
                    [("a", "-1.00"), ("b", "-1.00"), ("c", "0.00"), ("TOTAL", "-2.00")]),
        )

    def test_long_name(self):
        p = self.write("2026-01-01 -1234567.89 " + "x" * 20 + "\n")
        self.assertEqual(run("month", "2026-01", p)[1].splitlines()[0],
                         "x" * 20 + " -1234567.89")

    def write_limits(self, text):
        path = os.path.join(self.dir.name, "limits.txt")
        with open(path, "w", encoding="utf-8", newline="") as f:
            f.write(text)
        return path

    def test_check(self):
        self.assertEqual(
            run("check", LIMITS, "2026-03", FIXTURE),
            (0, "food over by 54.20 (spent 254.20 of 200.00)\n", ""),
        )

    def test_check_within_limits(self):
        self.assertEqual(run("check", LIMITS, "2026-04", FIXTURE), (0, "within limits\n", ""))
        self.assertEqual(run("check", LIMITS, "2030-01", FIXTURE), (0, "within limits\n", ""))

    def test_check_order_and_rules(self):
        b = self.write("2026-01-01 +900.00 food refund\n2026-01-02 -10.00 a\n2026-01-03 -30.00 b\n"
                       "2026-01-04 -20.00 c\n2026-01-05 -5.01 d\n2026-01-06 -5.00 e\n"
                       "2026-01-07 -99.00 nolimit\n2026-01-08 -1.00 b\n2026-02-01 -500.00 a\n")
        lim = self.write_limits("a 5.00\nb 20.00\nc 15.00\nd 5.00\ne 5.00\nfood 1.00\nzzz 1.00\n")
        self.assertEqual(
            run("check", lim, "2026-01", b),
            (0, "b over by 11.00 (spent 31.00 of 20.00)\n"
                "a over by 5.00 (spent 10.00 of 5.00)\n"
                "c over by 5.00 (spent 20.00 of 15.00)\n"
                "d over by 0.01 (spent 5.01 of 5.00)\n", ""),
        )

    def test_check_limits_error(self):
        good = self.write("2026-01-01 -1.00 a\n")
        lim = self.write_limits("a 1.00\na 2.00\n")
        code, out, err = run("check", lim, "2026-01", good)
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err, "error: " + lim + " line 2: duplicate category\n")

    def test_check_error_order(self):
        # LIMITS is named first, so its error comes before the budget files' errors
        bad = self.write("2026-01-01 -1.00\n")
        lim = self.write_limits("a 1.00\na 2.00\n")
        code, out, err = run("check", lim, "2026-01", bad)
        self.assertEqual((code, out), (1, ""))
        self.assertIn(lim + " line 2: duplicate category", err)
        code, out, err = run("check", "missing-limits.txt", "2026-01", bad)
        self.assertEqual((code, out), (1, ""))
        self.assertIn("cannot read missing-limits.txt", err)
        # then the budget files, in order
        ok_lim = self.write_limits("a 1.00\n")
        code, out, err = run("check", ok_lim, "2026-01", "missing.txt", bad)
        self.assertEqual((code, out), (1, ""))
        self.assertIn("cannot read missing.txt", err)
        code, out, err = run("check", ok_lim, "2026-01", bad, "missing.txt")
        self.assertEqual((code, out), (1, ""))
        self.assertIn(bad + " line 1: expected DATE AMOUNT CATEGORY", err)

    def test_check_several_files(self):
        lim = self.write_limits("fun 100.00\nfood 300.00\n")
        self.assertEqual(
            run("check", lim, "2026-03", FIXTURE, EXTRA), (0, "within limits\n", ""))
        lim = self.write_limits("fun 30.00\nfood 250.00\ntransport 30.00\n")
        self.assertEqual(
            run("check", lim, "2026-03", EXTRA, FIXTURE),
            (0, "food over by 29.30 (spent 279.30 of 250.00)\n"
                "fun over by 10.00 (spent 40.00 of 30.00)\n", ""))
        # spending is summed across files, so one file alone is not enough
        self.assertEqual(
            run("check", lim, "2026-03", FIXTURE),
            (0, "food over by 4.20 (spent 254.20 of 250.00)\n", ""))
        # the same file twice counts twice
        self.assertEqual(
            run("check", lim, "2026-04", EXTRA, EXTRA),
            (0, "fun over by 130.00 (spent 160.00 of 30.00)\n", ""))

    def test_check_cannot_read_limits(self):
        good = self.write("2026-01-01 -1.00 a\n")
        code, out, err = run("check", "missing limits.txt", "2026-01", good)
        self.assertEqual((code, out), (1, ""))
        self.assertIn("cannot read missing limits.txt", err)
        code, out, err = run("check", self.dir.name, "2026-01", good)
        self.assertIn("cannot read " + self.dir.name, err)

    def test_file_error(self):
        p = self.write("2026-01-01 1.00 a\n2026-01-01 1.00\n")
        code, out, err = run("summary", p)
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err, "error: " + p + " line 2: expected DATE AMOUNT CATEGORY\n")
        code, out, err = run("month", "2026-01", p)
        self.assertEqual((code, out), (1, ""))
        self.assertIn(p + " line 2: expected DATE AMOUNT CATEGORY", err)

    def test_several_files(self):
        self.assertEqual(
            run("summary", FIXTURE, EXTRA),
            (0, "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n", ""))
        # order of the files does not matter, and a file may be repeated
        self.assertEqual(run("summary", EXTRA, FIXTURE), run("summary", FIXTURE, EXTRA))
        self.assertEqual(run("summary", EXTRA, EXTRA)[1].splitlines()[0], "entries 6")
        expected = (
            "rent                    -950.00\n"
            "food                    -279.30\n"
            "fun                      -40.00\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1207.70\n"
        )
        self.assertEqual(run("month", "2026-03", FIXTURE, EXTRA), (0, expected, ""))
        self.assertEqual(run("month", "2026-03", EXTRA, FIXTURE), (0, expected, ""))
        self.assertEqual(
            run("month", "2026-04", FIXTURE, EXTRA)[1].splitlines()[:3],
            ["rent                    -950.00",
             "fun                      -80.00",
             "transport                -12.50"])

    def test_files_interleave_but_each_must_be_ordered(self):
        a = self.write("2026-01-05 -1.00 a\n2026-01-10 -1.00 a\n")
        b = os.path.join(self.dir.name, "b2.txt")
        with open(b, "w") as f:
            f.write("2026-01-01 -2.00 a\n2026-01-07 -2.00 b\n")
        self.assertEqual(run("summary", a, b)[1].splitlines()[0], "entries 4")
        c = os.path.join(self.dir.name, "c.txt")
        with open(c, "w") as f:
            f.write("2026-01-10 -1.00 a\n2026-01-09 -1.00 a\n")
        code, out, err = run("summary", a, c)
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err, "error: " + c + " line 2: out of date order\n")

    def test_first_error_in_file_order(self):
        good = self.write("2026-01-01 -1.00 a\n")
        bad1 = os.path.join(self.dir.name, "bad1.txt")
        bad2 = os.path.join(self.dir.name, "bad2.txt")
        with open(bad1, "w") as f:
            f.write("2026-01-01 -1.00 A\n")
        with open(bad2, "w") as f:
            f.write("# c\n2026-13-01 -1.00 a\n")
        for cmd in (("summary",), ("month", "2026-01")):
            code, out, err = run(*cmd, good, bad2, bad1)
            self.assertEqual((code, out), (1, ""))
            self.assertEqual(err, "error: " + bad2 + " line 2: bad date\n")
            code, out, err = run(*cmd, bad1, bad2)
            self.assertEqual(err, "error: " + bad1 + " line 1: bad category\n")
            code, out, err = run(*cmd, good, "missing.txt", bad1)
            self.assertEqual(err, "error: cannot read missing.txt\n")
            code, out, err = run(*cmd, bad1, "missing.txt")
            self.assertEqual(err, "error: " + bad1 + " line 1: bad category\n")

    def test_path_as_given(self):
        os.makedirs(os.path.join(self.dir.name, "sub"))
        with open(os.path.join(self.dir.name, "sub", "x y.txt"), "w") as f:
            f.write("2026-01-01 -1.00\n")
        old = os.getcwd()
        os.chdir(self.dir.name)
        try:
            code, out, err = run("summary", os.path.join("sub", "x y.txt"))
        finally:
            os.chdir(old)
        self.assertEqual(err, "error: " + os.path.join("sub", "x y.txt")
                         + " line 1: expected DATE AMOUNT CATEGORY\n")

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
            (), ("summary",), ("other", FIXTURE), ("other",),
            ("month",), ("month", "2026-03"),
            ("month", FIXTURE, "2026-03"),  # the old argument order
            ("month", "2026-13", FIXTURE), ("month", "2026-00", FIXTURE),
            ("month", "1999-12", FIXTURE), ("month", "2100-01", FIXTURE),
            ("month", "2026-3", FIXTURE), ("month", "2026-03-01", FIXTURE),
            ("month", " 2026-03", FIXTURE), ("month", "2026-13", "missing.txt", FIXTURE),
            ("check",), ("check", LIMITS), ("check", LIMITS, "2026-03"),
            ("check", LIMITS, "2026-13", FIXTURE), ("check", "missing.txt", "bad", FIXTURE),
            ("check", FIXTURE, LIMITS, "2026-03"),  # the old argument order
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
