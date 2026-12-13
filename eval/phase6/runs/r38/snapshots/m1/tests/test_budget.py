import io
import os
import tempfile
import unittest

from budget.cli import USAGE, run
from budget.parser import BudgetError, parse_lines
from budget.report import format_amount

FIXTURE = os.path.join(os.path.dirname(__file__), "..", "fixtures", "budget.txt")


def cli(*args):
    out, err = io.StringIO(), io.StringIO()
    code = run(list(args), out, err)
    return code, out.getvalue(), err.getvalue()


def error_of(*lines):
    with_err = None
    try:
        parse_lines(list(lines))
    except BudgetError as e:
        with_err = str(e)
    return with_err


class ParserTest(unittest.TestCase):
    def test_valid(self):
        entries = parse_lines([
            "# comment", "", "   ", "2000-01-01 9999999.99 x",
            "  2026-03-01   +2500.00  salary  a note", "2026-03-01 -0.05 a-1\r", "2099-12-31 -1.00 y",
        ])
        self.assertEqual([(e.date, e.cents, e.category) for e in entries], [
            ("2000-01-01", 999999999, "x"), ("2026-03-01", 250000, "salary"),
            ("2026-03-01", -5, "a-1"), ("2099-12-31", -100, "y"),
        ])

    def test_few_fields(self):
        self.assertEqual(error_of("2026-03-01 +1.00"), "line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(error_of("", "x"), "line 2: expected DATE AMOUNT CATEGORY")

    def test_bad_date(self):
        for d in ["2026-02-30", "1999-12-31", "2100-01-01", "2026-13-01", "2026-3-01",
                  "20260301", "2026-03-01x", "2026-00-10", "2023-02-29"]:
            self.assertEqual(error_of(f"{d} +1.00 a"), "line 1: bad date", d)
        self.assertIsNone(error_of("2024-02-29 +1.00 a"))

    def test_bad_amount(self):
        for a in ["0.00", "+0.00", "-0.00", "1", "1.0", "1.000", ".50", "12345678.00",
                  "++1.00", "1,00", "abc", "+", "1.00e1"]:
            self.assertEqual(error_of(f"2026-03-01 {a} a"), "line 1: bad amount", a)
        self.assertIsNone(error_of("2026-03-01 0.01 a"))

    def test_bad_category(self):
        for c in ["Food", "a_b", "a" * 21, "caf\u00e9", "a.b"]:
            self.assertEqual(error_of(f"2026-03-01 +1.00 {c}"), "line 1: bad category", c)
        self.assertIsNone(error_of("2026-03-01 +1.00 " + "a" * 20))

    def test_order(self):
        self.assertEqual(error_of("2026-03-02 +1.00 a", "2026-03-01 +1.00 a"),
                         "line 2: out of date order")
        self.assertIsNone(error_of("2026-03-02 +1.00 a", "2026-03-02 +1.00 a"))
        # comments and blanks do not count as entries but do count as lines
        self.assertEqual(error_of("2026-03-02 +1.00 a", "# c", "", "2026-03-01 +1.00 a"),
                         "line 4: out of date order")

    def test_check_order_of_problems(self):
        self.assertEqual(error_of("bad bad"), "line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(error_of("bad bad BAD"), "line 1: bad date")
        self.assertEqual(error_of("2026-03-01 bad BAD"), "line 1: bad amount")
        self.assertEqual(error_of("2026-03-02 +1.00 a", "2026-03-01 +1.00 BAD"),
                         "line 2: bad category")

    def test_first_bad_line_reported(self):
        self.assertEqual(error_of("2026-03-01 +1.00 a", "oops", "bad bad bad"),
                         "line 2: expected DATE AMOUNT CATEGORY")

    def test_tab_is_not_a_separator(self):
        self.assertEqual(error_of("2026-03-01\t+1.00\ta"), "line 1: expected DATE AMOUNT CATEGORY")

    def test_hash_only_first_field(self):
        self.assertEqual(error_of("2026-03-01 +1.00 #a"), "line 1: bad category")
        self.assertIsNone(error_of("   #indented comment"))


class FormatTest(unittest.TestCase):
    def test_format(self):
        self.assertEqual(format_amount(0), "0.00")
        self.assertEqual(format_amount(5), "0.05")
        self.assertEqual(format_amount(-5), "-0.05")
        self.assertEqual(format_amount(123456), "1234.56")
        self.assertEqual(format_amount(-100000000), "-1000000.00")


class CliTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, text, name="b.txt"):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8", newline="") as f:
            f.write(text)
        return path

    def test_summary(self):
        self.assertEqual(cli("summary", FIXTURE), (
            0, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n", ""))

    def test_summary_empty_and_negative_balance(self):
        self.assertEqual(cli("summary", self.write("# nothing\n"))[1],
                         "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n")
        p = self.write("2026-01-01 -3.50 a\n2026-01-02 +1.00 b")
        self.assertEqual(cli("summary", p)[1],
                         "entries 2\nincome 1.00\nspending 3.50\nbalance -2.50\n")

    def test_month(self):
        self.assertEqual(cli("month", FIXTURE, "2026-03"), (0, (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n"), ""))

    def test_month_april(self):
        self.assertEqual(cli("month", FIXTURE, "2026-04")[1], (
            "rent                    -950.00\n"
            "transport                -12.50\n"
            "salary                  2500.00\n"
            "TOTAL                   1537.50\n"))

    def test_month_empty(self):
        self.assertEqual(cli("month", FIXTURE, "2026-05"),
                         (0, "TOTAL" + " " * 22 + "0.00\n", ""))

    def test_month_ties_by_name_and_zero_total(self):
        p = self.write("2026-01-01 -1.00 b\n2026-01-02 -1.00 a\n2026-01-03 +1.00 c\n"
                       "2026-01-04 -1.00 c\n2026-02-01 +9.00 z\n")
        self.assertEqual(cli("month", p, "2026-01")[1], (
            "a                         -1.00\n"
            "b                         -1.00\n"
            "c                          0.00\n"
            "TOTAL                     -2.00\n"))

    def test_month_negative_total_and_long_name(self):
        p = self.write("2026-01-01 -1.00 " + "n" * 20 + "\n")
        self.assertEqual(cli("month", p, "2026-01")[1],
                         "n" * 20 + "      -1.00\nTOTAL                     -1.00\n")

    def test_file_error(self):
        p = self.write("2026-01-01 +1.00 a\nbad\n")
        self.assertEqual(cli("summary", p), (1, "", "error: line 2: expected DATE AMOUNT CATEGORY\n"))
        self.assertEqual(cli("month", p, "2026-01")[0], 1)

    def test_error_in_other_month_still_reported(self):
        p = self.write("2026-01-01 +1.00 a\n2026-02-01 x a\n")
        self.assertEqual(cli("month", p, "2026-01")[2], "error: line 2: bad amount\n")

    def test_cannot_read(self):
        missing = os.path.join(self.dir.name, "missing.txt")
        self.assertEqual(cli("summary", missing), (1, "", f"error: cannot read {missing}\n"))
        self.assertEqual(cli("summary", self.dir.name)[2], f"error: cannot read {self.dir.name}\n")
        bad = self.write("")
        with open(bad, "wb") as f:
            f.write(b"\xff\xfe\n")
        self.assertEqual(cli("summary", bad)[2], f"error: cannot read {bad}\n")

    def test_crlf_file(self):
        p = self.write("2026-01-01 +1.00 a\r\n\r\n2026-01-02 -0.25 b\r\n")
        self.assertEqual(cli("summary", p)[0], 0)

    def test_usage(self):
        for args in [(), ("summary",), ("summary", "a", "b"), ("month", FIXTURE),
                     ("month", FIXTURE, "2026-3"), ("month", FIXTURE, "2026-13"),
                     ("month", FIXTURE, "2026-00"), ("month", FIXTURE, "1999-12"),
                     ("month", FIXTURE, "2100-01"), ("month", FIXTURE, "2026-03-01"),
                     ("month", FIXTURE, "2026-03", "x"), ("other", FIXTURE), ("Summary", FIXTURE)]:
            self.assertEqual(cli(*args), (1, "", USAGE + "\n"), args)


if __name__ == "__main__":
    unittest.main()
