import datetime
import os
import unittest

from budget.ledger import Entry, load_file, parse_text
from budget.report import check, format_amount, month, summary

FIXTURE = os.path.join(os.path.dirname(__file__), "..", "fixtures", "budget.txt")
LIMITS = {"food": 20000, "transport": 3000, "rent": 95000, "fun": 5000}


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
        entries = load_file(FIXTURE)
        self.assertEqual(
            summary(entries),
            [
                "entries 9",
                "income 5000.00",
                "spending 2189.70",
                "balance 2810.30",
            ],
        )

    def test_empty_budget(self):
        self.assertEqual(
            summary([]),
            ["entries 0", "income 0.00", "spending 0.00", "balance 0.00"],
        )

    def test_negative_balance(self):
        entries = parse_text("2026-03-01 +1.00 pay\n2026-03-01 -2.50 food\n")
        self.assertEqual(summary(entries)[3], "balance -1.50")


class CheckTest(unittest.TestCase):
    def test_fixture_march(self):
        self.assertEqual(
            check(load_file(FIXTURE), LIMITS, 2026, 3),
            ["food over by 54.20 (spent 254.20 of 200.00)"],
        )

    def test_fixture_april_is_within_limits(self):
        self.assertEqual(check(load_file(FIXTURE), LIMITS, 2026, 4), ["within limits"])

    def test_month_without_entries_is_within_limits(self):
        self.assertEqual(check(load_file(FIXTURE), LIMITS, 2026, 5), ["within limits"])

    def test_no_limits_is_within_limits(self):
        self.assertEqual(check(load_file(FIXTURE), {}, 2026, 3), ["within limits"])

    def test_equal_to_limit_is_not_over(self):
        entries = parse_text("2026-03-01 -50.00 fun\n")
        self.assertEqual(check(entries, {"fun": 5000}, 2026, 3), ["within limits"])

    def test_one_cent_over_is_over(self):
        entries = parse_text("2026-03-01 -50.01 fun\n")
        self.assertEqual(
            check(entries, {"fun": 5000}, 2026, 3),
            ["fun over by 0.01 (spent 50.01 of 50.00)"],
        )

    def test_income_does_not_count(self):
        entries = parse_text("2026-03-01 +500.00 food\n2026-03-02 -10.00 food\n")
        self.assertEqual(check(entries, {"food": 1000}, 2026, 3), ["within limits"])

    def test_spending_is_summed_per_category_and_income_is_not_netted(self):
        entries = parse_text(
            "2026-03-01 -100.00 food\n"
            "2026-03-02 +500.00 food\n"
            "2026-03-03 -100.00 food\n"
        )
        self.assertEqual(
            check(entries, {"food": 15000}, 2026, 3),
            ["food over by 50.00 (spent 200.00 of 150.00)"],
        )

    def test_categories_without_limits_are_not_checked(self):
        entries = parse_text("2026-03-01 -999.00 luxury\n")
        self.assertEqual(check(entries, {"food": 100}, 2026, 3), ["within limits"])

    def test_limited_category_without_spending_is_within_limits(self):
        entries = parse_text("2026-03-01 -1.00 food\n")
        self.assertEqual(check(entries, {"food": 100, "rent": 95000}, 2026, 3), ["within limits"])

    def test_other_months_and_years_are_excluded(self):
        entries = parse_text(
            "2025-03-01 -999.00 food\n"
            "2026-02-28 -999.00 food\n"
            "2026-03-01 -10.00 food\n"
            "2026-04-01 -999.00 food\n"
        )
        self.assertEqual(check(entries, {"food": 1000}, 2026, 3), ["within limits"])

    def test_largest_excess_first_then_name(self):
        entries = parse_text(
            "2026-03-01 -30.00 zeta\n"
            "2026-03-01 -20.00 alpha\n"
            "2026-03-01 -25.00 beta\n"
            "2026-03-01 -10.00 gamma\n"
        )
        limits = {"zeta": 1000, "alpha": 1000, "beta": 1500, "gamma": 500}
        self.assertEqual(
            check(entries, limits, 2026, 3),
            [
                "zeta over by 20.00 (spent 30.00 of 10.00)",
                "alpha over by 10.00 (spent 20.00 of 10.00)",
                "beta over by 10.00 (spent 25.00 of 15.00)",
                "gamma over by 5.00 (spent 10.00 of 5.00)",
            ],
        )

    def test_equal_excess_sorts_by_name(self):
        entries = parse_text("2026-03-01 -20.00 zeta\n2026-03-01 -20.00 alpha\n")
        self.assertEqual(
            check(entries, {"zeta": 1000, "alpha": 1000}, 2026, 3),
            [
                "alpha over by 10.00 (spent 20.00 of 10.00)",
                "zeta over by 10.00 (spent 20.00 of 10.00)",
            ],
        )


class MonthTest(unittest.TestCase):
    def test_fixture_march(self):
        entries = load_file(FIXTURE)
        self.assertEqual(
            month(entries, 2026, 3),
            [
                "rent                    -950.00",
                "food                    -254.20",
                "transport                -23.00",
                "salary                  2500.00",
                "TOTAL                   1272.80",
            ],
        )

    def test_fixture_april(self):
        entries = load_file(FIXTURE)
        self.assertEqual(
            month(entries, 2026, 4),
            [
                "rent                    -950.00",
                "transport                -12.50",
                "salary                  2500.00",
                "TOTAL                   1537.50",
            ],
        )

    def test_month_without_entries_prints_only_total(self):
        entries = load_file(FIXTURE)
        self.assertEqual(month(entries, 2026, 5), ["TOTAL                      0.00"])

    def test_equal_totals_sort_by_name(self):
        entries = parse_text(
            "2026-03-01 -5.00 zeta\n"
            "2026-03-01 -5.00 alpha\n"
            "2026-03-01 -5.00 mid\n"
        )
        names = [line.split()[0] for line in month(entries, 2026, 3)[:-1]]
        self.assertEqual(names, ["alpha", "mid", "zeta"])

    def test_category_summing_to_zero_is_listed(self):
        entries = parse_text("2026-03-01 +5.00 refund\n2026-03-02 -5.00 refund\n")
        self.assertEqual(
            month(entries, 2026, 3),
            [
                f"{'refund':<20} {'0.00':>10}",
                f"{'TOTAL':<20} {'0.00':>10}",
            ],
        )

    def test_other_months_are_excluded(self):
        entries = parse_text("2026-02-28 -1.00 food\n2026-03-01 -2.00 food\n2026-04-01 -4.00 food\n")
        self.assertEqual(month(entries, 2026, 3)[-1], "TOTAL                     -2.00")

    def test_same_month_other_year_is_excluded(self):
        entries = parse_text("2025-03-01 -1.00 food\n2026-03-01 -2.00 food\n")
        self.assertEqual(month(entries, 2026, 3)[-1], "TOTAL                     -2.00")

    def test_columns_are_fixed_width(self):
        entries = [Entry(datetime.date(2026, 3, 1), -123456789, "x" * 20, 1)]
        line = month(entries, 2026, 3)[0]
        self.assertEqual(line[:20], "x" * 20)
        self.assertEqual(line[20], " ")


if __name__ == "__main__":
    unittest.main()
