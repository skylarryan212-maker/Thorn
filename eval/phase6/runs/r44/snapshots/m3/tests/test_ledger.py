import datetime
import os
import tempfile
import unittest

from budget.ledger import (
    BudgetError,
    Entry,
    load_file,
    parse_amount,
    parse_date,
    parse_month,
    parse_text,
)


def problem(text):
    """Return the message of the BudgetError that parse_text raises for `text`."""
    try:
        parse_text(text)
    except BudgetError as error:
        return str(error)
    raise AssertionError("no error for: " + repr(text))


class ParseLineTest(unittest.TestCase):
    def test_fields_and_sign(self):
        entries = parse_text(
            "2026-03-01 +2500.00 salary March pay\n"
            "2026-03-02 -54.20 food weekly shop\n"
            "2026-03-03 7.50 misc\n"
        )
        self.assertEqual(
            entries,
            [
                Entry(datetime.date(2026, 3, 1), 250000, "salary", 1),
                Entry(datetime.date(2026, 3, 2), -5420, "food", 2),
                Entry(datetime.date(2026, 3, 3), 750, "misc", 3),
            ],
        )

    def test_note_is_ignored(self):
        entries = parse_text("2026-03-01 -1.00 food 2026-03-09 -9.99 more -5.00 x\n")
        self.assertEqual(entries[0].category, "food")
        self.assertEqual(entries[0].cents, -100)

    def test_one_or_more_spaces_separate_fields(self):
        entries = parse_text("2026-03-01    -1.00   food   note\n")
        self.assertEqual(entries[0].category, "food")

    def test_leading_and_trailing_spaces(self):
        entries = parse_text("   2026-03-01 -1.00 food   \n")
        self.assertEqual(len(entries), 1)

    def test_blank_space_and_comment_lines_are_skipped(self):
        text = "# header\n\n   \n  # indented comment\n2026-03-01 -1.00 food\n"
        entries = parse_text(text)
        self.assertEqual([entry.line for entry in entries], [5])

    def test_empty_text_has_no_entries(self):
        self.assertEqual(parse_text(""), [])

    def test_crlf_line_endings_from_load_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "b.txt")
            with open(path, "w", encoding="utf-8", newline="\r\n") as handle:
                handle.write("2026-03-01 -1.00 food\n2026-03-02 -2.00 food\n")
            entries = load_file(path)
        self.assertEqual([entry.cents for entry in entries], [-100, -200])

    def test_utf8_bom_is_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "b.txt")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("﻿2026-03-01 -1.00 food\n")
            entries = load_file(path)
        self.assertEqual(entries[0].cents, -100)


class DateTest(unittest.TestCase):
    def test_valid_dates(self):
        self.assertEqual(parse_date("2000-01-01"), datetime.date(2000, 1, 1))
        self.assertEqual(parse_date("2099-12-31"), datetime.date(2099, 12, 31))
        self.assertEqual(parse_date("2028-02-29"), datetime.date(2028, 2, 29))

    def test_invalid_dates(self):
        for text in [
            "1999-12-31",
            "2100-01-01",
            "2026-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-03-00",
            "2026-3-01",
            "26-03-01",
            "2026/03/01",
            "2026-03-1",
            "20260301",
            "2026-03-01x",
        ]:
            with self.subTest(text=text):
                self.assertIsNone(parse_date(text))

    def test_bad_date_error(self):
        self.assertEqual(problem("2026-02-30 -1.00 food\n"), "line 1: bad date")


class AmountTest(unittest.TestCase):
    def test_valid_amounts(self):
        self.assertEqual(parse_amount("5.00"), 500)
        self.assertEqual(parse_amount("+5.00"), 500)
        self.assertEqual(parse_amount("-5.00"), -500)
        self.assertEqual(parse_amount("-0.01"), -1)
        self.assertEqual(parse_amount("1234567.89"), 123456789)
        self.assertEqual(parse_amount("0000001.10"), 110)

    def test_invalid_amounts(self):
        for text in [
            "0.00",
            "+0.00",
            "-0.00",
            "12345678.00",
            "1.5",
            "1.000",
            "1",
            ".50",
            "1.",
            "1,00",
            "+-1.00",
            "--1.00",
            "1.00-",
            "$1.00",
            "1e3",
        ]:
            with self.subTest(text=text):
                self.assertIsNone(parse_amount(text))

    def test_bad_amount_error(self):
        self.assertEqual(problem("2026-03-01 1.5 food\n"), "line 1: bad amount")


class CategoryTest(unittest.TestCase):
    def test_valid_categories(self):
        for name in ["a", "food", "food-2", "7", "x" * 20, "-"]:
            with self.subTest(name=name):
                entries = parse_text(f"2026-03-01 -1.00 {name}\n")
                self.assertEqual(entries[0].category, name)

    def test_invalid_categories(self):
        for name in ["Food", "food_x", "food.x", "x" * 21, "café"]:
            with self.subTest(name=name):
                self.assertEqual(
                    problem(f"2026-03-01 -1.00 {name}\n"), "line 1: bad category"
                )


class ErrorTest(unittest.TestCase):
    def test_too_few_fields(self):
        self.assertEqual(problem("2026-03-01 -1.00\n"), "line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(problem("2026-03-01\n"), "line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(problem("\n\n  2026-03-01\n"), "line 3: expected DATE AMOUNT CATEGORY")

    def test_line_number_counts_every_line(self):
        text = "# c\n\n2026-03-01 -1.00 food\n2026-03-02 -1.00 Food\n"
        self.assertEqual(problem(text), "line 4: bad category")

    def test_first_bad_line_is_reported(self):
        text = "2026-03-01 -1.00 food\n2026-13-01 -1.00 food\nbad\n"
        self.assertEqual(problem(text), "line 2: bad date")

    def test_checks_run_in_order(self):
        # bad date beats bad amount and bad category
        self.assertEqual(problem("2026-13-01 0.00 FOOD\n"), "line 1: bad date")
        # bad amount beats bad category
        self.assertEqual(problem("2026-03-01 0.00 FOOD\n"), "line 1: bad amount")
        # bad category beats out-of-order date
        text = "2026-03-05 -1.00 food\n2026-03-01 -1.00 FOOD\n"
        self.assertEqual(problem(text), "line 2: bad category")
        # out-of-order date is reported when everything else is fine
        text = "2026-03-05 -1.00 food\n2026-03-01 -1.00 food\n"
        self.assertEqual(problem(text), "line 2: out of date order")

    def test_same_date_is_allowed(self):
        entries = parse_text("2026-03-01 -1.00 food\n2026-03-01 -2.00 rent\n")
        self.assertEqual(len(entries), 2)

    def test_comments_do_not_affect_date_order(self):
        text = "2026-03-05 -1.00 food\n# 2026-01-01 not an entry\n2026-03-05 -1.00 food\n"
        self.assertEqual(len(parse_text(text)), 2)

    def test_cannot_read_missing_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "missing.txt")
            with self.assertRaises(BudgetError) as caught:
                load_file(path)
        self.assertEqual(str(caught.exception), f"cannot read {path}")

    def test_cannot_read_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(BudgetError) as caught:
                load_file(directory)
        self.assertEqual(str(caught.exception), f"cannot read {directory}")


class LoadFileErrorTest(unittest.TestCase):
    def test_error_names_the_file_as_given(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "b.txt")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("2026-03-01 -1.00 food\n2026-03-01 -1.00 Food\n")
            with self.assertRaises(BudgetError) as caught:
                load_file(path)
        self.assertEqual(str(caught.exception), f"{path} line 2: bad category")


class MonthTest(unittest.TestCase):
    def test_valid_months(self):
        self.assertEqual(parse_month("2026-03"), (2026, 3))
        self.assertEqual(parse_month("2000-01"), (2000, 1))
        self.assertEqual(parse_month("2099-12"), (2099, 12))

    def test_invalid_months(self):
        for text in ["2026-3", "2026-00", "2026-13", "1999-01", "2100-01", "2026/03", "202603", "2026-03 "]:
            with self.subTest(text=text):
                self.assertIsNone(parse_month(text))


if __name__ == "__main__":
    unittest.main()
