import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest

from budget.cli import USAGE, main

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
FIXTURE = os.path.join(ROOT, "fixtures", "budget.txt")
LIMITS = os.path.join(ROOT, "fixtures", "limits.txt")


def run(argv):
    """Run main(argv) and return (status, stdout, stderr)."""
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = main(argv)
    return status, out.getvalue(), err.getvalue()


class SummaryCommandTest(unittest.TestCase):
    def test_fixture(self):
        status, out, err = run(["summary", FIXTURE])
        self.assertEqual(status, 0)
        self.assertEqual(
            out,
            "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n",
        )
        self.assertEqual(err, "")


class MonthCommandTest(unittest.TestCase):
    def test_fixture_march(self):
        status, out, err = run(["month", FIXTURE, "2026-03"])
        self.assertEqual(status, 0)
        self.assertEqual(
            out,
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n",
        )
        self.assertEqual(err, "")

    def test_month_without_entries(self):
        status, out, _ = run(["month", FIXTURE, "2026-05"])
        self.assertEqual(status, 0)
        self.assertEqual(out, "TOTAL                      0.00\n")


class CheckCommandTest(unittest.TestCase):
    def test_over_limit(self):
        status, out, err = run(["check", FIXTURE, LIMITS, "2026-03"])
        self.assertEqual(status, 0)
        self.assertEqual(out, "food over by 54.20 (spent 254.20 of 200.00)\n")
        self.assertEqual(err, "")

    def test_within_limits(self):
        status, out, err = run(["check", FIXTURE, LIMITS, "2026-04"])
        self.assertEqual(status, 0)
        self.assertEqual(out, "within limits\n")
        self.assertEqual(err, "")

    def test_file_is_read_before_limits(self):
        # both files are bad: the budget file is named first, so its error is reported
        with tempfile.TemporaryDirectory() as directory:
            bad_budget = os.path.join(directory, "budget.txt")
            bad_limits = os.path.join(directory, "limits.txt")
            with open(bad_budget, "w", encoding="utf-8") as handle:
                handle.write("2026-13-01 -1.00 food\n")
            with open(bad_limits, "w", encoding="utf-8") as handle:
                handle.write("food 0.00\n")
            status, out, err = run(["check", bad_budget, bad_limits, "2026-03"])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: line 1: bad date\n")

    def test_missing_limits_file(self):
        status, out, err = run(["check", FIXTURE, "no-such-limits.txt", "2026-03"])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-limits.txt\n")

    def test_missing_budget_file_is_reported_before_limits(self):
        status, out, err = run(["check", "no-such-file.txt", "no-such-limits.txt", "2026-03"])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-file.txt\n")

    def test_bad_limits_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "limits.txt")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("food 200.00\nrent 950.00 weekly\n")
            status, out, err = run(["check", FIXTURE, path, "2026-03"])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: limits line 2: expected CATEGORY AMOUNT\n")


class ErrorCommandTest(unittest.TestCase):
    def assert_failure(self, argv, expected_error):
        status, out, err = run(argv)
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, expected_error + "\n")

    def test_usage_for_unknown_command(self):
        self.assert_failure(["report", FIXTURE], USAGE)

    def test_usage_for_no_arguments(self):
        self.assert_failure([], USAGE)

    def test_usage_for_wrong_argument_count(self):
        self.assert_failure(["summary"], USAGE)
        self.assert_failure(["summary", FIXTURE, "extra"], USAGE)
        self.assert_failure(["month", FIXTURE], USAGE)
        self.assert_failure(["month", FIXTURE, "2026-03", "extra"], USAGE)
        self.assert_failure(["check", FIXTURE, "2026-03"], USAGE)
        self.assert_failure(["check", FIXTURE, LIMITS, "2026-03", "extra"], USAGE)

    def test_usage_for_bad_month(self):
        for text in ["2026-3", "2026-00", "2026-13", "1999-01", "2100-01", "2026/03"]:
            with self.subTest(text=text):
                self.assert_failure(["month", FIXTURE, text], USAGE)
                self.assert_failure(["check", FIXTURE, LIMITS, text], USAGE)

    def test_bad_month_is_usage_even_if_files_are_missing(self):
        self.assert_failure(["month", "no-such-file.txt", "2026-13"], USAGE)
        self.assert_failure(["check", "no-such-file.txt", "no-such-limits.txt", "2026-13"], USAGE)

    def test_cannot_read_missing_file(self):
        self.assert_failure(["summary", "no-such-file.txt"], "error: cannot read no-such-file.txt")
        self.assert_failure(["month", "no-such-file.txt", "2026-03"], "error: cannot read no-such-file.txt")

    def test_bad_file_reports_first_bad_line(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "bad.txt")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("2026-03-01 +10.00 pay\n2026-03-02 -1.00 Food\n2026-03-03 0.00 x\n")
            self.assert_failure(["summary", path], "error: line 2: bad category")
            self.assert_failure(["month", path, "2026-03"], "error: line 2: bad category")

    def test_bad_file_gives_no_partial_output(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "order.txt")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("2026-03-05 -1.00 food\n2026-03-01 -1.00 food\n")
            self.assert_failure(["summary", path], "error: line 2: out of date order")


class ProgramTest(unittest.TestCase):
    """Run the real entry point, `python -m budget`, as a user would."""

    def run_program(self, *args):
        return subprocess.run(
            [sys.executable, "-m", "budget", *args],
            cwd=ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
        )

    def test_summary(self):
        result = self.run_program("summary", os.path.join("fixtures", "budget.txt"))
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.splitlines()[0], "entries 9")
        self.assertEqual(result.stderr, "")

    def test_check(self):
        result = self.run_program(
            "check", os.path.join("fixtures", "budget.txt"), os.path.join("fixtures", "limits.txt"), "2026-03"
        )
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "food over by 54.20 (spent 254.20 of 200.00)\n")
        self.assertEqual(result.stderr, "")

    def test_usage_exit_status(self):
        result = self.run_program()
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, USAGE + "\n")


if __name__ == "__main__":
    unittest.main()
