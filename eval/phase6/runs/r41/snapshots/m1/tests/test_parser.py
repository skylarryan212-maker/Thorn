import os
import tempfile
import unittest
from datetime import date

from budget.parser import BudgetError, Entry, parse_lines, parse_month, read_budget

from .support import budget_file


def one(line: str) -> Entry:
    """Parse one line and return its entry."""
    (entry,) = parse_lines([line])
    return entry


class ValidEntriesTest(unittest.TestCase):
    def test_income_and_spending(self):
        entries = parse_lines([
            "2026-03-01 +2500.00 salary March pay",
            "2026-03-02 -54.20 food weekly shop",
        ])
        self.assertEqual(entries, [
            Entry(date(2026, 3, 1), 250000, "salary"),
            Entry(date(2026, 3, 2), -5420, "food"),
        ])

    def test_sign_is_optional_and_cents_are_exact(self):
        self.assertEqual(one("2026-03-01 12.05 misc").cents, 1205)
        self.assertEqual(one("2026-03-01 1234567.99 misc").cents, 123456799)
        self.assertEqual(one("2026-03-01 -0.01 misc").cents, -1)

    def test_note_is_ignored_and_may_be_absent(self):
        self.assertEqual(one("2026-03-01 -5.00 food"), Entry(date(2026, 3, 1), -500, "food"))
        self.assertEqual(
            one("2026-03-01 -5.00 food a note: with #, -3.00 and more"),
            Entry(date(2026, 3, 1), -500, "food"),
        )

    def test_fields_separated_by_several_spaces(self):
        self.assertEqual(one("2026-03-01    -5.00   food    note").cents, -500)

    def test_blank_and_space_only_lines_and_comments_are_ignored(self):
        entries = parse_lines([
            "",
            "    ",
            "# March 2026",
            "   # indented comment",
            "2026-03-01 -5.00 food",
        ])
        self.assertEqual(len(entries), 1)

    def test_empty_input_has_no_entries(self):
        self.assertEqual(parse_lines([]), [])

    def test_entries_may_share_a_date(self):
        entries = parse_lines(["2026-03-01 -1.00 a", "2026-03-01 -2.00 b"])
        self.assertEqual(len(entries), 2)

    def test_date_limits_and_leap_day(self):
        one("2024-02-29 -1.00 a")
        one("2000-01-01 -1.00 a")
        one("2099-12-31 -1.00 a")

    def test_largest_amount(self):
        self.assertEqual(one("2026-03-01 9999999.99 a").cents, 999999999)

    def test_category_limits(self):
        self.assertEqual(one("2026-03-01 -1.00 " + "a" * 20).category, "a" * 20)
        self.assertEqual(one("2026-03-01 -1.00 9-z-0").category, "9-z-0")


class ErrorTest(unittest.TestCase):
    def assert_error(self, lines, message: str):
        with self.assertRaises(BudgetError) as raised:
            parse_lines(lines)
        self.assertEqual(str(raised.exception), message)

    def test_fewer_than_three_fields(self):
        self.assert_error(["2026-03-01 -5.00"], "line 1: expected DATE AMOUNT CATEGORY")
        self.assert_error(["2026-03-01"], "line 1: expected DATE AMOUNT CATEGORY")
        self.assert_error(["x"], "line 1: expected DATE AMOUNT CATEGORY")

    def test_bad_dates(self):
        for date_text in [
            "2026-02-30",   # not a real day
            "2023-02-29",   # not a leap year
            "2026-13-01",   # no such month
            "2026-00-10",
            "1999-12-31",   # year before 2000
            "2100-01-01",   # year after 2099
            "2026-3-01",    # wrong shape
            "26-03-01",
            "2026/03/01",
            "20260301",
            "2026-03-1x",
        ]:
            with self.subTest(date=date_text):
                self.assert_error([f"{date_text} -1.00 food"], "line 1: bad date")

    def test_bad_amounts(self):
        for amount in [
            "0.00", "+0.00", "-0.00",          # zero is not allowed
            "5", "5.0", "5.000", ".50",        # exactly two digits after the point
            "5.", "12345678.00",               # more than 7 digits before the point
            "--5.00", "+-5.00", "5.00.00",
            "5,00", "$5.00", "5.0a",
        ]:
            with self.subTest(amount=amount):
                self.assert_error([f"2026-03-01 {amount} food"], "line 1: bad amount")

    def test_bad_categories(self):
        for category in [
            "Food",               # uppercase
            "food_x",             # underscore
            "food.x",
            "a" * 21,             # too long
            "café",          # not ASCII
        ]:
            with self.subTest(category=category):
                self.assert_error([f"2026-03-01 -1.00 {category}"], "line 1: bad category")

    def test_out_of_date_order(self):
        self.assert_error(
            ["2026-03-02 -1.00 a", "2026-03-01 -1.00 b"],
            "line 2: out of date order",
        )

    def test_checks_run_in_order(self):
        # bad date and bad amount: date is reported
        self.assert_error(["2026-02-30 0.00 Food"], "line 1: bad date")
        # bad amount and bad category: amount is reported
        self.assert_error(["2026-03-01 0.00 Food"], "line 1: bad amount")
        # bad category and out of order: category is reported
        self.assert_error(
            ["2026-03-05 -1.00 a", "2026-03-01 -1.00 Food"],
            "line 2: bad category",
        )

    def test_line_number_counts_every_line(self):
        self.assert_error(
            [
                "# header",
                "",
                "2026-03-01 -1.00 food",
                "   ",
                "2026-03-01 -1.00 Food",
            ],
            "line 5: bad category",
        )

    def test_first_bad_line_is_reported(self):
        self.assert_error(
            ["2026-03-01 -1.00 Food", "2026-02-30 -1.00 food"],
            "line 1: bad category",
        )


class ReadBudgetTest(unittest.TestCase):
    def test_crlf_line_endings(self):
        with budget_file("2026-03-01 -1.00 food\r\n2026-03-02 -2.00 food\r\n", newline="") as path:
            self.assertEqual(len(read_budget(path)), 2)

    def test_utf8_byte_order_mark_is_skipped(self):
        with budget_file("﻿2026-03-01 -1.00 food\n") as path:
            self.assertEqual(read_budget(path)[0].cents, -100)

    def test_error_names_the_line_in_the_file(self):
        with budget_file("# c\n\n2026-03-01 -1.00 food\n2026-03-01 -1.00 Food\n") as path:
            with self.assertRaises(BudgetError) as raised:
                read_budget(path)
        self.assertEqual(str(raised.exception), "line 4: bad category")

    def test_missing_file(self):
        with self.assertRaises(BudgetError) as raised:
            read_budget("no-such-file-here.txt")
        self.assertEqual(str(raised.exception), "cannot read no-such-file-here.txt")

    def test_file_that_is_not_text(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "bin.txt")
            with open(path, "wb") as handle:
                handle.write(b"\xff\xfe\x00\x81")
            with self.assertRaises(BudgetError) as raised:
                read_budget(path)
        self.assertEqual(str(raised.exception), f"cannot read {path}")

    def test_directory_cannot_be_read(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(BudgetError) as raised:
                read_budget(directory)
        self.assertEqual(str(raised.exception), f"cannot read {directory}")


class ParseMonthTest(unittest.TestCase):
    def test_valid_months(self):
        self.assertEqual(parse_month("2026-03"), (2026, 3))
        self.assertEqual(parse_month("2000-01"), (2000, 1))
        self.assertEqual(parse_month("2099-12"), (2099, 12))

    def test_invalid_months(self):
        for text in ["2026-00", "2026-13", "1999-01", "2100-01", "2026-3",
                     "2026-03-01", "202603", "", "2026-03 "]:
            with self.subTest(month=text):
                self.assertIsNone(parse_month(text))


if __name__ == "__main__":
    unittest.main()
