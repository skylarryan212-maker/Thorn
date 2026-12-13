import io
import os
import tempfile
import unittest

from budget.cli import USAGE, run
from budget.parser import BudgetError, parse_lines
from budget.report import format_amount

FIXTURE = os.path.join(os.path.dirname(__file__), "..", "fixtures", "budget.txt")
EXTRA = os.path.join(os.path.dirname(__file__), "..", "fixtures", "extra.txt")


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
        self.assertEqual(cli("month", "2026-03", FIXTURE), (0, (
            "rent                    -950.00\n"
            "food                    -254.20\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1272.80\n"), ""))

    def test_month_april(self):
        self.assertEqual(cli("month", "2026-04", FIXTURE)[1], (
            "rent                    -950.00\n"
            "transport                -12.50\n"
            "salary                  2500.00\n"
            "TOTAL                   1537.50\n"))

    def test_month_empty(self):
        self.assertEqual(cli("month", "2026-05", FIXTURE),
                         (0, "TOTAL" + " " * 22 + "0.00\n", ""))

    def test_month_ties_by_name_and_zero_total(self):
        p = self.write("2026-01-01 -1.00 b\n2026-01-02 -1.00 a\n2026-01-03 +1.00 c\n"
                       "2026-01-04 -1.00 c\n2026-02-01 +9.00 z\n")
        self.assertEqual(cli("month", "2026-01", p)[1], (
            "a                         -1.00\n"
            "b                         -1.00\n"
            "c                          0.00\n"
            "TOTAL                     -2.00\n"))

    def test_month_negative_total_and_long_name(self):
        p = self.write("2026-01-01 -1.00 " + "n" * 20 + "\n")
        self.assertEqual(cli("month", "2026-01", p)[1],
                         "n" * 20 + "      -1.00\nTOTAL                     -1.00\n")

    def test_file_error(self):
        p = self.write("2026-01-01 +1.00 a\nbad\n")
        self.assertEqual(cli("summary", p),
                         (1, "", f"error: {p} line 2: expected DATE AMOUNT CATEGORY\n"))
        self.assertEqual(cli("month", "2026-01", p)[0], 1)

    def test_error_in_other_month_still_reported(self):
        p = self.write("2026-01-01 +1.00 a\n2026-02-01 x a\n")
        self.assertEqual(cli("month", "2026-01", p)[2], f"error: {p} line 2: bad amount\n")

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
        for args in [(), ("summary",), ("month",), ("month", "2026-03"), ("month", FIXTURE),
                     ("month", "2026-3", FIXTURE), ("month", "2026-13", FIXTURE),
                     ("month", "2026-00", FIXTURE), ("month", "1999-12", FIXTURE),
                     ("month", "2100-01", FIXTURE), ("month", "2026-03-01", FIXTURE),
                     ("month", FIXTURE, "2026-03"), ("other", FIXTURE), ("Summary", FIXTURE)]:
            self.assertEqual(cli(*args), (1, "", USAGE + "\n"), args)

    def test_usage_text(self):
        self.assertEqual(USAGE, "usage: budget summary FILE... | budget month YYYY-MM FILE..."
                         " | budget check LIMITS YYYY-MM FILE...")

    def test_usage_comes_before_reading(self):
        self.assertEqual(cli("month", "2026-13", "missing"), (1, "", USAGE + "\n"))

    # several files

    def test_summary_several_files(self):
        self.assertEqual(cli("summary", FIXTURE, EXTRA), (
            0, "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n", ""))

    def test_month_several_files(self):
        self.assertEqual(cli("month", "2026-03", FIXTURE, EXTRA), (0, (
            "rent                    -950.00\n"
            "food                    -279.30\n"
            "fun                      -40.00\n"
            "transport                -23.00\n"
            "salary                  2500.00\n"
            "TOTAL                   1207.70\n"), ""))
        self.assertEqual(cli("month", "2026-03", EXTRA, FIXTURE)[1],
                         cli("month", "2026-03", FIXTURE, EXTRA)[1])

    def test_same_file_twice_counts_twice(self):
        self.assertEqual(cli("summary", EXTRA, EXTRA)[1].splitlines()[0], "entries 6")

    def test_files_may_interleave(self):
        a = self.write("2026-01-05 -1.00 a\n2026-01-20 -1.00 a\n", "a.txt")
        b = self.write("2026-01-10 -1.00 a\n", "b.txt")
        self.assertEqual(cli("summary", a, b)[0], 0)
        self.assertEqual(cli("month", "2026-01", a, b)[1],
                         "a                         -3.00\nTOTAL                     -3.00\n")

    def test_each_file_must_be_in_order_by_itself(self):
        a = self.write("2026-02-01 -1.00 a\n", "a.txt")
        b = self.write("2026-01-01 -1.00 a\n", "b.txt")
        self.assertEqual(cli("summary", a, b)[0], 0)  # fine: each file is in order
        c = self.write("2026-02-01 -1.00 a\n2026-01-01 -1.00 a\n", "c.txt")
        self.assertEqual(cli("summary", a, c),
                         (1, "", f"error: {c} line 2: out of date order\n"))

    def test_error_names_file_as_given(self):
        good = self.write("2026-01-01 -1.00 a\n", "good.txt")
        bad = self.write("2026-01-01 -1.00 a\n2026-01-02 -1.00 BAD\n", "bad.txt")
        self.assertEqual(cli("summary", good, bad),
                         (1, "", f"error: {bad} line 2: bad category\n"))
        rel = os.path.relpath(bad)
        self.assertEqual(cli("month", "2026-01", good, rel),
                         (1, "", f"error: {rel} line 2: bad category\n"))

    def test_first_error_in_order_of_files(self):
        bad1 = self.write("x\n", "bad1.txt")
        bad2 = self.write("2026-01-01 0.00 a\n", "bad2.txt")
        missing = os.path.join(self.dir.name, "missing.txt")
        self.assertEqual(cli("summary", FIXTURE, bad2, bad1)[2],
                         f"error: {bad2} line 1: bad amount\n")
        self.assertEqual(cli("summary", FIXTURE, missing, bad1)[2],
                         f"error: cannot read {missing}\n")
        self.assertEqual(cli("summary", bad1, missing)[2],
                         f"error: {bad1} line 1: expected DATE AMOUNT CATEGORY\n")
        self.assertEqual(cli("summary", bad1, missing)[1], "")


if __name__ == "__main__":
    unittest.main()
