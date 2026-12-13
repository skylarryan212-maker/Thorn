import unittest
from datetime import date

from budget.parser import Entry, parse_lines, read_budget, read_limits
from budget.report import check_lines, format_amount, month_lines, summary_lines

from .support import FIXTURE, LIMITS_FIXTURE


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


class CheckTest(unittest.TestCase):
    def test_fixture(self):
        lines = check_lines(read_budget(FIXTURE), read_limits(LIMITS_FIXTURE), 2026, 3)
        self.assertEqual(lines, ["food over by 54.20 (spent 254.20 of 200.00)"])

    def test_spending_exactly_at_the_limit_is_within(self):
        entries = entries_of("2026-03-01 -10.00 food")
        self.assertEqual(check_lines(entries, {"food": 1000}, 2026, 3), ["within limits"])

    def test_one_cent_over(self):
        entries = entries_of("2026-03-01 -10.01 food")
        self.assertEqual(check_lines(entries, {"food": 1000}, 2026, 3),
                         ["food over by 0.01 (spent 10.01 of 10.00)"])

    def test_no_limits_and_no_entries(self):
        self.assertEqual(check_lines([], {}, 2026, 3), ["within limits"])

    def test_categories_without_limits_are_not_checked(self):
        entries = entries_of("2026-03-01 -500.00 fun")
        self.assertEqual(check_lines(entries, {"food": 100}, 2026, 3), ["within limits"])

    def test_limit_with_no_spending_is_within(self):
        entries = entries_of("2026-03-01 -1.00 food")
        self.assertEqual(check_lines(entries, {"fun": 5000}, 2026, 3), ["within limits"])

    def test_income_does_not_count_as_spending(self):
        entries = entries_of("2026-03-01 +500.00 fun", "2026-03-02 -10.00 fun")
        self.assertEqual(check_lines(entries, {"fun": 1000}, 2026, 3), ["within limits"])
        entries = entries_of("2026-03-01 +500.00 fun", "2026-03-02 -60.00 fun")
        self.assertEqual(check_lines(entries, {"fun": 5000}, 2026, 3),
                         ["fun over by 10.00 (spent 60.00 of 50.00)"])

    def test_only_the_named_month_counts(self):
        entries = entries_of("2026-02-28 -100.00 food", "2026-03-01 -10.00 food",
                             "2026-04-01 -100.00 food")
        self.assertEqual(check_lines(entries, {"food": 1000}, 2026, 3), ["within limits"])

    def test_spending_is_summed_across_the_month(self):
        entries = entries_of("2026-03-01 -60.00 fun", "2026-03-31 -60.00 fun")
        self.assertEqual(check_lines(entries, {"fun": 5000}, 2026, 3),
                         ["fun over by 70.00 (spent 120.00 of 50.00)"])

    def test_largest_excess_first_then_name(self):
        entries = entries_of(
            "2026-03-01 -100.00 beta",   # over by 50.00
            "2026-03-01 -80.00 alpha",   # over by 30.00
            "2026-03-01 -90.00 gamma",   # over by 50.00
            "2026-03-01 -5.00 delta",    # within
        )
        limits = {"alpha": 5000, "beta": 5000, "gamma": 4000, "delta": 1000}
        self.assertEqual(check_lines(entries, limits, 2026, 3), [
            "beta over by 50.00 (spent 100.00 of 50.00)",
            "gamma over by 50.00 (spent 90.00 of 40.00)",
            "alpha over by 30.00 (spent 80.00 of 50.00)",
        ])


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
