import io
import os
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout

from budget.cli import USAGE, main

from .support import FIXTURE, budget_file


def run(*args: str) -> tuple[int, str, str]:
    """Run the command line and return (status, stdout, stderr)."""
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        status = main(list(args))
    return status, out.getvalue(), err.getvalue()


class SummaryCommandTest(unittest.TestCase):
    def test_fixture(self):
        status, out, err = run("summary", FIXTURE)
        self.assertEqual(status, 0)
        self.assertEqual(out, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n")
        self.assertEqual(err, "")

    def test_file_error_prints_nothing_on_stdout(self):
        with budget_file("2026-03-01 -1.00 food\n2026-03-01 -1.00 Food\n") as path:
            status, out, err = run("summary", path)
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: line 2: bad category\n")

    def test_unreadable_file(self):
        status, out, err = run("summary", "no-such-file-here.txt")
        self.assertEqual(status, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "error: cannot read no-such-file-here.txt\n")


class MonthCommandTest(unittest.TestCase):
    def test_fixture(self):
        status, out, err = run("month", FIXTURE, "2026-03")
        self.assertEqual(status, 0)
        self.assertEqual(out, (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n"
        ))
        self.assertEqual(err, "")

    def test_month_without_entries(self):
        status, out, err = run("month", FIXTURE, "2026-05")
        self.assertEqual(status, 0)
        self.assertEqual(out, "TOTAL                      0.00\n")

    def test_bad_file_is_reported(self):
        with budget_file("2026-03-01 -1.00\n") as path:
            status, out, err = run("month", path, "2026-03")
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, "error: line 1: expected DATE AMOUNT CATEGORY\n")

    def test_unreadable_file(self):
        status, out, err = run("month", "no-such-file-here.txt", "2026-03")
        self.assertEqual((status, out), (1, ""))
        self.assertEqual(err, "error: cannot read no-such-file-here.txt\n")

    def test_bad_month_is_a_usage_error_before_the_file_is_read(self):
        for month in ["2026-13", "2026-00", "1999-01", "2100-01", "2026-3", "March"]:
            with self.subTest(month=month):
                status, out, err = run("month", "no-such-file-here.txt", month)
                self.assertEqual((status, out), (1, ""))
                self.assertEqual(err, USAGE + "\n")


class UsageTest(unittest.TestCase):
    def test_usage_errors(self):
        for args in [
            [],
            ["help"],
            ["--help"],
            ["summary"],
            ["summary", FIXTURE, "extra"],
            ["month"],
            ["month", FIXTURE],
            ["month", FIXTURE, "2026-03", "extra"],
            ["total", FIXTURE],
        ]:
            with self.subTest(args=args):
                status, out, err = run(*args)
                self.assertEqual((status, out), (1, ""))
                self.assertEqual(err, USAGE + "\n")

    def test_usage_message_text(self):
        self.assertEqual(USAGE, "usage: budget summary FILE | budget month FILE YYYY-MM")


class ModuleEntryPointTest(unittest.TestCase):
    def test_python_m_budget_runs_the_program(self):
        import subprocess
        import sys

        project = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        result = subprocess.run(
            [sys.executable, "-m", "budget", "summary", FIXTURE],
            cwd=project,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n")
        self.assertEqual(result.stderr, "")

    def test_python_m_budget_error_exit_status(self):
        import subprocess
        import sys

        project = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        result = subprocess.run(
            [sys.executable, "-m", "budget"],
            cwd=project,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, USAGE + "\n")


if __name__ == "__main__":
    unittest.main()
