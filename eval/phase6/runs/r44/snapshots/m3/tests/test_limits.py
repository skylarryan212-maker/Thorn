import os
import tempfile
import unittest

from budget.ledger import BudgetError
from budget.limits import load_limits, parse_limit_amount, parse_limits_text

FIXTURE = os.path.join(os.path.dirname(__file__), "..", "fixtures", "limits.txt")


def problem(text):
    """Return the message of the BudgetError that parse_limits_text raises for `text`."""
    try:
        parse_limits_text(text)
    except BudgetError as error:
        return str(error)
    raise AssertionError("no error for: " + repr(text))


class ParseLimitsTest(unittest.TestCase):
    def test_valid_limits(self):
        limits = parse_limits_text("food 200.00\ntransport 30.00\nrent 950.00\nfun 50.00\n")
        self.assertEqual(limits, {"food": 20000, "transport": 3000, "rent": 95000, "fun": 5000})

    def test_fixture(self):
        limits = load_limits(FIXTURE)
        self.assertEqual(limits["food"], 20000)
        self.assertEqual(len(limits), 4)

    def test_comments_blank_and_space_lines_are_skipped(self):
        text = "# monthly limits\n\n   \n  # indented\nfood 1.00\n"
        self.assertEqual(parse_limits_text(text), {"food": 100})

    def test_spaces_separate_fields_and_surround_them(self):
        self.assertEqual(parse_limits_text("   food    1.00   \n"), {"food": 100})

    def test_empty_file_has_no_limits(self):
        self.assertEqual(parse_limits_text(""), {})

    def test_amount_digits(self):
        self.assertEqual(parse_limits_text("food 1234567.89\n"), {"food": 123456789})
        self.assertEqual(parse_limits_text("food 0.01\n"), {"food": 1})

    def test_valid_amounts_only(self):
        for text in ["0.01", "1234567.89"]:
            with self.subTest(text=text):
                self.assertIsNotNone(parse_limit_amount(text))
        for text in [
            "+5.00",
            "-5.00",
            "0.00",
            "5",
            "5.5",
            "5.000",
            ".50",
            "12345678.00",
            "5,00",
            "$5.00",
        ]:
            with self.subTest(text=text):
                self.assertIsNone(parse_limit_amount(text))

    def test_expected_two_fields(self):
        self.assertEqual(problem("food\n"), "limits line 1: expected CATEGORY AMOUNT")
        self.assertEqual(problem("food 1.00 weekly\n"), "limits line 1: expected CATEGORY AMOUNT")
        self.assertEqual(problem("food 1.00 weekly note\n"), "limits line 1: expected CATEGORY AMOUNT")

    def test_bad_category(self):
        for name in ["Food", "food_x", "x" * 21, "café"]:
            with self.subTest(name=name):
                self.assertEqual(problem(f"{name} 1.00\n"), "limits line 1: bad category")

    def test_bad_amount(self):
        for amount in ["+5.00", "-5.00", "0.00", "5", "12345678.00", "5.5"]:
            with self.subTest(amount=amount):
                self.assertEqual(problem(f"food {amount}\n"), "limits line 1: bad amount")

    def test_duplicate_category(self):
        text = "food 1.00\n# c\nrent 2.00\nfood 3.00\n"
        self.assertEqual(problem(text), "limits line 4: duplicate category")

    def test_first_bad_line_is_reported_and_line_numbers_count_every_line(self):
        text = "# c\n\nfood 1.00\nrent\nFood 1.00\n"
        self.assertEqual(problem(text), "limits line 4: expected CATEGORY AMOUNT")

    def test_checks_run_in_order(self):
        self.assertEqual(problem("Food 0.00 extra\n"), "limits line 1: expected CATEGORY AMOUNT")
        self.assertEqual(problem("Food 0.00\n"), "limits line 1: bad category")
        self.assertEqual(problem("food 0.00\n"), "limits line 1: bad amount")
        text = "food 1.00\nfood 0.00\n"
        self.assertEqual(problem(text), "limits line 2: bad amount")

    def test_cannot_read_missing_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "missing.txt")
            with self.assertRaises(BudgetError) as caught:
                load_limits(path)
        self.assertEqual(str(caught.exception), f"cannot read {path}")


class LoadLimitsErrorTest(unittest.TestCase):
    def test_error_names_the_file_as_given(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "limits.txt")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("food 1.00\nrent 2.00\nrent 3.00\n")
            with self.assertRaises(BudgetError) as caught:
                load_limits(path)
        self.assertEqual(str(caught.exception), f"{path} limits line 3: duplicate category")


if __name__ == "__main__":
    unittest.main()
