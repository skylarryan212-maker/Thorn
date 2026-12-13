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
EXTRA = os.path.join(ROOT, "fixtures", "extra.txt")
LIMITS = os.path.join(ROOT, "fixtures", "limits.txt")


def run(argv):
    """Run main(argv) and return (status, stdout, stderr)."""
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = main(argv)
    return status, out.getvalue(), err.getvalue()


def write(directory, name, text):
    """Write `text` to `directory/name` and return the path."""
    path = os.path.join(directory, name)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)
    return path


class SummaryCommandTest(unittest.TestCase):
    def test_fixture(self):
        status, out, err = run(["summary", FIXTURE])
        self.assertEqual(status, 0)
        self.assertEqual(
            out,
            "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n",
        )
        self.assertEqual(err, "")

    def test_several_files_are_pooled(self):
        status, out, err = run(["summary", FIXTURE, EXTRA])
        self.assertEqual(status, 0)
        self.assertEqual(
            out,
            "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n",
        )
        self.assertEqual(err, "")

    def test_files_may_interleave_by_date(self):
        with tempfile.TemporaryDirectory() as directory:
            first = write(directory, "a.txt", "2026-03-01 +10.00 pay\n2026-03-05 -1.00 food\n")
            second = write(directory, "b.txt", "2026-03-02 -2.00 food\n2026-03-03 -3.00 food\n")
            status, out, err = run(["summary", first, second])
        self.assertEqual(status, 0)
        self.assertEqual(out, "entries 4\nincome 10.00\nspending 6.00\nbalance 4.00\n")
        self.assertEqual(err, "")

    def test_each_file_must_be_in_date_order(self):
        with tempfile.TemporaryDirectory() as directory:
            first = write(directory, "a.txt", "2026-03-05 -1.00 food\n")
            second = write(directory, "b.txt", "2026-03-06 -1.00 food\n2026-03-01 -1.00 food\n")
            status, out, err = run(["summary", first, second])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, f"error: {second} line 2: out of date order\n")


class MonthCommandTest(unittest.TestCase):
    def test_fixture_march(self):
        status, out, err = run(["month", "2026-03", FIXTURE])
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
        status, out, _ = run(["month", "2026-05", FIXTURE])
        self.assertEqual(status, 0)
        self.assertEqual(out, "TOTAL                      0.00\n")

    def test_march_covers_both_files(self):
        status, out, err = run(["month", "2026-03", FIXTURE, EXTRA])
        self.assertEqual(status, 0)
        self.assertEqual(
            out,
            "rent                    -950.00\n"
            "food                    -279.30\n"
            "fun                      -40.00\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1207.70\n",
        )
        self.assertEqual(err, "")

    def test_file_order_does_not_change_totals(self):
        _, forward, _ = run(["month", "2026-03", FIXTURE, EXTRA])
        _, backward, _ = run(["month", "2026-03", EXTRA, FIXTURE])
        self.assertEqual(forward, backward)


class CheckCommandTest(unittest.TestCase):
    def test_over_limit(self):
        status, out, err = run(["check", LIMITS, "2026-03", FIXTURE])
        self.assertEqual(status, 0)
        self.assertEqual(out, "food over by 54.20 (spent 254.20 of 200.00)\n")
        self.assertEqual(err, "")

    def test_within_limits(self):
        status, out, err = run(["check", LIMITS, "2026-04", FIXTURE])
        self.assertEqual(status, 0)
        self.assertEqual(out, "within limits\n")
        self.assertEqual(err, "")

    def test_spending_from_several_files(self):
        status, out, err = run(["check", LIMITS, "2026-03", FIXTURE, EXTRA])
        self.assertEqual(status, 0)
        self.assertEqual(out, "food over by 79.30 (spent 279.30 of 200.00)\n")
        self.assertEqual(err, "")

    def test_april_across_files(self):
        status, out, _ = run(["check", LIMITS, "2026-04", FIXTURE, EXTRA])
        self.assertEqual(status, 0)
        self.assertEqual(out, "fun over by 30.00 (spent 80.00 of 50.00)\n")

    def test_limits_file_is_read_first(self):
        # both files are bad: the limits file is named first, so its error is reported
        with tempfile.TemporaryDirectory() as directory:
            bad_budget = write(directory, "budget.txt", "2026-13-01 -1.00 food\n")
            bad_limits = write(directory, "limits.txt", "food 0.00\n")
            status, out, err = run(["check", bad_limits, "2026-03", bad_budget])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, f"error: {bad_limits} limits line 1: bad amount\n")

    def test_budget_files_are_read_in_order(self):
        with tempfile.TemporaryDirectory() as directory:
            good = write(directory, "good.txt", "2026-03-01 -1.00 food\n")
            bad_first = write(directory, "bad1.txt", "2026-13-01 -1.00 food\n")
            bad_second = write(directory, "bad2.txt", "2026-03-01 -1.00 Food\n")
            status, _, err = run(["check", LIMITS, "2026-03", good, bad_first, bad_second])
        self.assertEqual(status, 1)
        self.assertEqual(err, f"error: {bad_first} line 1: bad date\n")

    def test_missing_limits_file(self):
        status, out, err = run(["check", "no-such-limits.txt", "2026-03", FIXTURE])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-limits.txt\n")

    def test_missing_budget_file_is_reported_after_limits(self):
        status, out, err = run(["check", "no-such-limits.txt", "2026-03", "no-such-file.txt"])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-limits.txt\n")

        status, out, err = run(["check", LIMITS, "2026-03", FIXTURE, "no-such-file.txt"])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-file.txt\n")

    def test_bad_limits_file_names_the_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = write(directory, "limits.txt", "food 200.00\nrent 950.00 weekly\n")
            status, out, err = run(["check", path, "2026-03", FIXTURE])
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, f"error: {path} limits line 2: expected CATEGORY AMOUNT\n")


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

    def test_usage_when_no_budget_file_is_given(self):
        self.assert_failure(["summary"], USAGE)
        self.assert_failure(["month", "2026-03"], USAGE)
        self.assert_failure(["check", LIMITS, "2026-03"], USAGE)
        self.assert_failure(["check", LIMITS], USAGE)

    def test_usage_for_old_argument_order(self):
        self.assert_failure(["month", FIXTURE, "2026-03"], USAGE)
        self.assert_failure(["check", FIXTURE, LIMITS, "2026-03"], USAGE)

    def test_usage_for_bad_month(self):
        for text in ["2026-3", "2026-00", "2026-13", "1999-01", "2100-01", "2026/03"]:
            with self.subTest(text=text):
                self.assert_failure(["month", text, FIXTURE], USAGE)
                self.assert_failure(["check", LIMITS, text, FIXTURE], USAGE)

    def test_bad_month_is_usage_even_if_files_are_missing(self):
        self.assert_failure(["month", "2026-13", "no-such-file.txt"], USAGE)
        self.assert_failure(["check", "no-such-limits.txt", "2026-13", "no-such-file.txt"], USAGE)

    def test_cannot_read_missing_file(self):
        self.assert_failure(["summary", "no-such-file.txt"], "error: cannot read no-such-file.txt")
        self.assert_failure(["month", "2026-03", "no-such-file.txt"], "error: cannot read no-such-file.txt")

    def test_first_missing_file_is_reported(self):
        self.assert_failure(
            ["summary", FIXTURE, "missing-1.txt", "missing-2.txt"],
            "error: cannot read missing-1.txt",
        )

    def test_bad_file_reports_first_bad_line_and_names_the_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = write(directory, "bad.txt", "2026-03-01 +10.00 pay\n2026-03-02 -1.00 Food\n2026-03-03 0.00 x\n")
            self.assert_failure(["summary", path], f"error: {path} line 2: bad category")
            self.assert_failure(["month", "2026-03", path], f"error: {path} line 2: bad category")

    def test_error_names_the_file_as_given(self):
        with tempfile.TemporaryDirectory() as directory:
            write(directory, "bad.txt", "2026-03-05 -1.00 food\n2026-03-01 -1.00 food\n")
            cwd = os.getcwd()
            os.chdir(directory)
            try:
                self.assert_failure(["summary", "bad.txt"], "error: bad.txt line 2: out of date order")
            finally:
                os.chdir(cwd)

    def test_bad_file_gives_no_partial_output(self):
        with tempfile.TemporaryDirectory() as directory:
            good = write(directory, "good.txt", "2026-03-01 -1.00 food\n")
            bad = write(directory, "bad.txt", "2026-03-05 -1.00 food\n2026-03-01 -1.00 food\n")
            self.assert_failure(["summary", good, bad], f"error: {bad} line 2: out of date order")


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

    def test_month_over_two_files(self):
        result = self.run_program(
            "month", "2026-03", os.path.join("fixtures", "budget.txt"), os.path.join("fixtures", "extra.txt")
        )
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.splitlines()[-1], "TOTAL                   1207.70")
        self.assertEqual(result.stderr, "")

    def test_check(self):
        result = self.run_program(
            "check", os.path.join("fixtures", "limits.txt"), "2026-03", os.path.join("fixtures", "budget.txt")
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
