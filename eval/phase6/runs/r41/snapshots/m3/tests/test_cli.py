import io
import os
import subprocess
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout

from budget.cli import USAGE, main

from .support import EXTRA_FIXTURE, FIXTURE, LIMITS_FIXTURE, PROJECT, budget_file


def run(*args: str) -> tuple[int, str, str]:
    """Run the command line and return (status, stdout, stderr)."""
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        status = main(list(args))
    return status, out.getvalue(), err.getvalue()


class SummaryCommandTest(unittest.TestCase):
    def test_one_file(self):
        status, out, err = run("summary", FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n")
        self.assertEqual(err, "")

    def test_several_files_are_combined(self):
        status, out, err = run("summary", FIXTURE, EXTRA_FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n")
        self.assertEqual(err, "")

    def test_file_error_prints_nothing_on_stdout(self):
        with budget_file("2026-03-01 -1.00 food\n2026-03-01 -1.00 Food\n") as path:
            status, out, err = run("summary", path)
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, f"error: {path} line 2: bad category\n")

    def test_error_in_a_later_file_names_that_file(self):
        with budget_file("2026-03-01 -1.00 food\n") as path, \
                budget_file("2026-03-01 -1.00 Food\n") as bad:
            status, out, err = run("summary", path, bad)
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, f"error: {bad} line 1: bad category\n")

    def test_first_file_named_is_checked_first(self):
        with budget_file("2026-03-01 -1.00 Food\n") as first, \
                budget_file("2026-03-01 -1.00 food 2026-02-30\n2026-03-01 -1.00 Food\n") as second:
            self.assertEqual(run("summary", first, second)[2],
                             f"error: {first} line 1: bad category\n")
            self.assertEqual(run("summary", second, first)[2],
                             f"error: {second} line 2: bad category\n")

    def test_dates_only_need_to_be_in_order_within_each_file(self):
        with budget_file("2026-03-05 -1.00 a\n") as first, \
                budget_file("2026-03-01 -1.00 b\n") as second:
            status, out, err = run("summary", first, second)
        self.assertEqual((status, err), (0, ""))
        self.assertEqual(out.splitlines()[0], "entries 2")

    def test_unreadable_file(self):
        status, out, err = run("summary", "no-such-file-here.txt")
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-file-here.txt\n")

    def test_unreadable_second_file(self):
        status, out, err = run("summary", FIXTURE, "no-such-file-here.txt")
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, "error: cannot read no-such-file-here.txt\n")


class MonthCommandTest(unittest.TestCase):
    def test_one_file(self):
        status, out, err = run("month", "2026-03", FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n"
        ))
        self.assertEqual(err, "")

    def test_several_files_are_combined(self):
        status, out, err = run("month", "2026-03", FIXTURE, EXTRA_FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, (
            "rent                    -950.00\n"
            "food                    -279.30\n"
            "fun                      -40.00\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1207.70\n"
        ))
        self.assertEqual(err, "")

    def test_month_without_entries(self):
        status, out, err = run("month", "2026-05", FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, "TOTAL                      0.00\n")

    def test_bad_file_is_reported(self):
        with budget_file("2026-03-01 -1.00\n") as path:
            status, out, err = run("month", "2026-03", path)
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, f"error: {path} line 1: expected DATE AMOUNT CATEGORY\n")

    def test_unreadable_file(self):
        status, out, err = run("month", "2026-03", "no-such-file-here.txt")
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, "error: cannot read no-such-file-here.txt\n")

    def test_bad_month_is_a_usage_error_before_any_file_is_read(self):
        for month in ["2026-13", "2026-00", "1999-01", "2100-01", "2026-3", "March"]:
            with self.subTest(month=month):
                status, out, err = run("month", month, "no-such-file-here.txt")
                self.assertEqual((status, out), (1, ""))
                self.assertEqual(err, USAGE + "\n")

    def test_old_argument_order_is_a_usage_error(self):
        status, out, err = run("month", FIXTURE, "2026-03")
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, USAGE + "\n")


class CheckCommandTest(unittest.TestCase):
    def test_one_file(self):
        status, out, err = run("check", LIMITS_FIXTURE, "2026-03", FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, "food over by 54.20 (spent 254.20 of 200.00)\n")
        self.assertEqual(err, "")

    def test_several_files_are_combined(self):
        status, out, err = run("check", LIMITS_FIXTURE, "2026-03", FIXTURE, EXTRA_FIXTURE)
        self.assertEqual((status, err), (0, ""))
        self.assertEqual(out, "food over by 79.30 (spent 279.30 of 200.00)\n")

    def test_several_files_in_april(self):
        status, out, err = run("check", LIMITS_FIXTURE, "2026-04", FIXTURE, EXTRA_FIXTURE)
        self.assertEqual((status, err), (0, ""))
        self.assertEqual(out, "fun over by 30.00 (spent 80.00 of 50.00)\n")

    def test_within_limits(self):
        status, out, err = run("check", LIMITS_FIXTURE, "2026-05", FIXTURE)
        self.assertEqual((status, out, err), (0, "within limits\n", ""))

    def test_budget_file_error_names_the_file(self):
        with budget_file("2026-03-01 -1.00 Food\n") as path:
            status, out, err = run("check", LIMITS_FIXTURE, "2026-03", path)
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, f"error: {path} line 1: bad category\n")

    def test_limits_error_names_the_limits_file(self):
        with budget_file("food 1.00\nfood 2.00\n") as limits_path:
            status, out, err = run("check", limits_path, "2026-03", FIXTURE)
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, f"error: {limits_path} line 2: duplicate category\n")

    def test_limits_file_is_read_before_the_budget_files(self):
        with budget_file("food 1.00\nFood 1.00\n") as limits_path, \
                budget_file("2026-03-01 -1.00 Food\n") as budget_path:
            status, out, err = run("check", limits_path, "2026-03", budget_path)
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, f"error: {limits_path} line 2: bad category\n")

    def test_unreadable_limits_file(self):
        status, out, err = run("check", "no-such-limits.txt", "2026-03", FIXTURE)
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, "error: cannot read no-such-limits.txt\n")

    def test_unreadable_budget_file(self):
        status, out, err = run("check", LIMITS_FIXTURE, "2026-03", "no-such-budget.txt")
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, "error: cannot read no-such-budget.txt\n")

    def test_bad_month_is_a_usage_error_before_any_file_is_read(self):
        for month in ["2026-13", "1999-01", "March"]:
            with self.subTest(month=month):
                status, out, err = run("check", "no-such-limits.txt", month, "no-such-budget.txt")
                self.assertEqual((status, out), (1, ""))
                self.assertEqual(err, USAGE + "\n")


class UsageTest(unittest.TestCase):
    def test_usage_errors(self):
        for args in [
            [],
            ["help"],
            ["--help"],
            ["summary"],
            ["month"],
            ["month", "2026-03"],
            ["month", FIXTURE, "2026-03"],
            ["check"],
            ["check", LIMITS_FIXTURE],
            ["check", LIMITS_FIXTURE, "2026-03"],
            ["check", FIXTURE, LIMITS_FIXTURE, "2026-03"],
            ["total", FIXTURE],
        ]:
            with self.subTest(args=args):
                status, out, err = run(*args)
                self.assertEqual((status, out), (1, ""))
                self.assertEqual(err, USAGE + "\n")

    def test_usage_message_text(self):
        self.assertEqual(
            USAGE,
            "usage: budget summary FILE... | budget month YYYY-MM FILE... "
            "| budget check LIMITS YYYY-MM FILE...",
        )


class ModuleEntryPointTest(unittest.TestCase):
    def python_m_budget(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, "-m", "budget", *args],
            cwd=PROJECT,
            capture_output=True,
            text=True,
        )

    def test_runs_the_program(self):
        result = self.python_m_budget("summary", FIXTURE)
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n")
        self.assertEqual(result.stderr, "")

    def test_error_exit_status(self):
        result = self.python_m_budget()
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, USAGE + "\n")


if __name__ == "__main__":
    unittest.main()
