import datetime
import unittest

from budget.parser import BudgetError, parse_amount, parse_date, parse_limits_text, parse_text


def err(text):
    with_error = None
    try:
        parse_text(text)
    except BudgetError as e:
        with_error = str(e)
    return with_error


class DateTest(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(parse_date("2024-02-29"), datetime.date(2024, 2, 29))
        self.assertIsNotNone(parse_date("2000-01-01"))
        self.assertIsNotNone(parse_date("2099-12-31"))

    def test_invalid(self):
        for s in ["2025-02-29", "1999-12-31", "2100-01-01", "2026-13-01", "2026-00-10",
                  "2026-1-01", "2026-01-1", "26-01-01", "2026/01/01", "", "2026-01-32",
                  "２０２６-01-01"]:
            self.assertIsNone(parse_date(s), s)


class AmountTest(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(parse_amount("+2500.00"), 250000)
        self.assertEqual(parse_amount("-0.05"), -5)
        self.assertEqual(parse_amount("7.50"), 750)
        self.assertEqual(parse_amount("9999999.99"), 999999999)

    def test_invalid(self):
        for s in ["0.00", "+0.00", "-0.00", "1", "1.5", "1.500", ".50", "12345678.00",
                  "++1.00", "1,00", "abc", "", "+", "1.00x", "١.00"]:
            self.assertIsNone(parse_amount(s), s)


class ParseTextTest(unittest.TestCase):
    def test_entries_and_ignored_lines(self):
        text = "# c\n\n   \n  # indented comment\n2026-03-01  +1.00   a-1 note here\n2026-03-01 -2.00 b\n"
        entries = parse_text(text)
        self.assertEqual([(e.cents, e.category) for e in entries], [(100, "a-1"), (-200, "b")])

    def test_empty(self):
        self.assertEqual(parse_text(""), [])

    def test_crlf(self):
        self.assertEqual(len(parse_text("2026-03-01 +1.00 a\r\n2026-03-02 +1.00 b\r\n")), 2)

    def test_too_few_fields(self):
        self.assertEqual(err("2026-03-01 +1.00\n"), "line 1: expected DATE AMOUNT CATEGORY")
        self.assertEqual(err("x\n"), "line 1: expected DATE AMOUNT CATEGORY")

    def test_tab_is_not_separator(self):
        self.assertEqual(err("2026-03-01\t+1.00\ta\n"), "line 1: expected DATE AMOUNT CATEGORY")

    def test_bad_fields(self):
        self.assertEqual(err("2026-02-30 +1.00 a"), "line 1: bad date")
        self.assertEqual(err("2026-02-01 0.00 a"), "line 1: bad amount")
        self.assertEqual(err("2026-02-01 1.00 A"), "line 1: bad category")
        self.assertEqual(err("2026-02-01 1.00 " + "a" * 21), "line 1: bad category")
        self.assertIsNone(err("2026-02-01 1.00 " + "a" * 20))

    def test_check_order(self):
        # bad date wins over bad amount; too few fields wins over everything
        self.assertEqual(err("bad bad bad"), "line 1: bad date")
        self.assertEqual(err("2026-01-01 bad BAD"), "line 1: bad amount")
        self.assertEqual(err("2026-01-01 1.00 BAD\n"), "line 1: bad category")
        self.assertEqual(err("2026-01-02 1.00 a\n2026-01-01 1.00 BAD\n"), "line 2: bad category")

    def test_date_order(self):
        self.assertEqual(err("2026-01-02 1.00 a\n2026-01-01 1.00 a\n"), "line 2: out of date order")
        self.assertIsNone(err("2026-01-02 1.00 a\n2026-01-02 1.00 a\n"))

    def test_first_error_and_line_numbers(self):
        text = "# x\n\n2026-01-01 1.00 a\n2026-01-01 x a\n2026-01-01 1.00 A\n"
        self.assertEqual(err(text), "line 4: bad amount")

    def test_comment_lines_not_validated_for_order(self):
        self.assertIsNone(err("2026-01-02 1.00 a\n# 2020-01-01\n"))


def limits_err(text):
    try:
        parse_limits_text(text)
    except BudgetError as e:
        return str(e)
    return None


class LimitsTest(unittest.TestCase):
    def test_valid(self):
        text = "# c\n\n   \nfood 200.00\n  rent   950.00  \n#x y z\n"
        self.assertEqual(parse_limits_text(text), {"food": 20000, "rent": 95000})
        self.assertEqual(parse_limits_text(""), {})

    def test_field_count(self):
        for t in ["food\n", "food 1.00 note\n", "food\t1.00\n"]:
            self.assertEqual(limits_err(t), "line 1: expected CATEGORY AMOUNT", t)

    def test_bad_category_and_amount(self):
        self.assertEqual(limits_err("Food 1.00"), "line 1: bad category")
        self.assertEqual(limits_err("Food x"), "line 1: bad category")
        self.assertEqual(limits_err("a" * 21 + " 1.00"), "line 1: bad category")
        for amt in ["+1.00", "-1.00", "1", "1.5", "12345678.00", "0.00", "x"]:
            self.assertEqual(limits_err("food " + amt), "line 1: bad amount", amt)
        self.assertIsNone(limits_err("food 9999999.99"))

    def test_duplicate(self):
        self.assertEqual(limits_err("# x\na 1.00\nb 1.00\na 2.00\n"),
                         "line 4: duplicate category")
        self.assertEqual(limits_err("a 1.00\na 0.00\n"), "line 2: bad amount")


class PathPrefixTest(unittest.TestCase):
    def test_budget_errors_name_the_file(self):
        with self.assertRaises(BudgetError) as cm:
            parse_text("2026-01-01 1.00 A", "my dir/a.txt")
        self.assertEqual(str(cm.exception), "my dir/a.txt line 1: bad category")

    def test_limits_errors_name_the_file(self):
        with self.assertRaises(BudgetError) as cm:
            parse_limits_text("a 1.00\na 2.00", "l.txt")
        self.assertEqual(str(cm.exception), "l.txt line 2: duplicate category")


if __name__ == "__main__":
    unittest.main()
