import unittest
from datetime import date

from budget.parser import Entry, parse_lines
from budget.report import format_amount, month_lines, summary_lines

from .support import FIXTURE


def entries_of(*lines: str):
    return parse_lines(lines)


class FormatAmountTest(unittest.TestCase):
    def test_format(self):
        self.assertEqual(format_amount(0), "0.00")
        self.assertEqual(format_amount(5), "0.05")
        self.assertEqual(format_amount(250000), "2500.00")
        self.assertEqual(format_amount(-95000), "-950.00")
        self.assertEqual(format_amount(-1), "-0.01")
        self.assertEqual(format_amount(-100), "-1.00")


class SummaryTest(unittest.TestCase):
    def test_fixture(self):
        from budget.parser import read_budget

        self.assertEqual(summary_lines(read_budget(FIXTURE)), [
            "entries 9",
            "income 5000.00",
            "spending 2189.70",
            "balance 2810.30",
        ])

    def test_empty(self):
        self.assertEqual(summary_lines([]), [
            "entries 0",
            "income 0.00",
            "spending 0.00",
            "balance 0.00",
        ])

    def test_negative_balance(self):
        entries = entries_of("2026-03-01 +1.00 a", "2026-03-01 -2.50 b")
        self.assertEqual(summary_lines(entries)[3], "balance -1.50")


class MonthTest(unittest.TestCase):
    def test_fixture_march(self):
        from budget.parser import read_budget

        self.assertEqual(month_lines(read_budget(FIXTURE), 2026, 3), [
            "rent                    -950.00",
            "food                    -254.20",
            "transport                -23.00",
            "salary                  2500.00",
            "TOTAL                   1272.80",
        ])

    def test_fixture_april(self):
        from budget.parser import read_budget

        self.assertEqual(month_lines(read_budget(FIXTURE), 2026, 4), [
            "rent                    -950.00",
            "transport                -12.50",
            "salary                  2500.00",
            "TOTAL                   1537.50",
        ])

    def test_month_without_entries(self):
        self.assertEqual(month_lines(entries_of("2026-03-01 -1.00 a"), 2026, 5), [
            "TOTAL                      0.00",
        ])

    def test_ties_are_sorted_by_name(self):
        entries = entries_of(
            "2026-03-01 -5.00 zeta",
            "2026-03-01 -5.00 alpha",
            "2026-03-01 -1.00 mid",
        )
        names = [line.split()[0] for line in month_lines(entries, 2026, 3)]
        self.assertEqual(names, ["alpha", "zeta", "mid", "TOTAL"])

    def test_categories_across_the_month_are_totalled(self):
        entries = entries_of(
            "2026-03-01 -1.00 food",
            "2026-03-31 -2.00 food",
            "2026-04-01 -100.00 food",
        )
        self.assertEqual(month_lines(entries, 2026, 3), [
            "food                      -3.00",
            "TOTAL                     -3.00",
        ])

    def test_a_category_that_nets_to_zero_is_still_listed(self):
        entries = entries_of("2026-03-01 +5.00 refund", "2026-03-02 -5.00 refund")
        self.assertEqual(month_lines(entries, 2026, 3), [
            "refund                     0.00",
            "TOTAL                      0.00",
        ])

    def test_long_category_name_fills_the_name_column(self):
        name = "a" * 20
        entries = [Entry(date(2026, 3, 1), -100, name)]
        self.assertEqual(month_lines(entries, 2026, 3), [
            name + " " + " " * 5 + "-1.00",
            "TOTAL" + " " * 15 + " " + " " * 5 + "-1.00",
        ])

    def test_line_width(self):
        entries = entries_of("2026-03-01 -123456.78 a")
        self.assertEqual(month_lines(entries, 2026, 3)[0], "a" + " " * 20 + "-123456.78")
        self.assertEqual(len(month_lines(entries, 2026, 3)[0]), 31)


if __name__ == "__main__":
    unittest.main()
