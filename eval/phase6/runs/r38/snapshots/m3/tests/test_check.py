import io
import os
import tempfile
import unittest

from budget.cli import USAGE, run
from budget.limits import check, parse_limits
from budget.parser import BudgetError, parse_lines

HERE = os.path.dirname(__file__)
FIXTURE = os.path.join(HERE, "..", "fixtures", "budget.txt")
LIMITS = os.path.join(HERE, "..", "fixtures", "limits.txt")
EXTRA = os.path.join(HERE, "..", "fixtures", "extra.txt")


def cli(*args):
    out, err = io.StringIO(), io.StringIO()
    code = run(list(args), out, err)
    return code, out.getvalue(), err.getvalue()


def limits_error(*lines):
    try:
        parse_limits(list(lines))
    except BudgetError as e:
        return str(e)
    return None


class LimitsParserTest(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(
            parse_limits(["# c", "", "  ", "food 200.00", "  rent   950.00\r", "a-1 0.01",
                          "x 9999999.99"]),
            {"food": 20000, "rent": 95000, "a-1": 1, "x": 999999999})

    def test_empty(self):
        self.assertEqual(parse_limits([]), {})

    def test_wrong_field_count(self):
        for line in ["food", "food 1.00 note", "food 1.00 #c"]:
            self.assertEqual(limits_error(line), "line 1: expected CATEGORY AMOUNT", line)
        self.assertEqual(limits_error("", "food\t1.00"), "line 2: expected CATEGORY AMOUNT")

    def test_bad_category(self):
        for c in ["Food", "a_b", "a" * 21, "caf\u00e9"]:
            self.assertEqual(limits_error(f"{c} 1.00"), "line 1: bad category", c)
        self.assertIsNone(limits_error("a" * 20 + " 1.00"))

    def test_bad_amount(self):
        for a in ["0.00", "1", "1.0", "1.000", ".50", "12345678.00", "+1.00", "-1.00", "abc"]:
            self.assertEqual(limits_error(f"food {a}"), "line 1: bad amount", a)

    def test_duplicate(self):
        self.assertEqual(limits_error("food 1.00", "# c", "rent 2.00", "food 3.00"),
                         "line 4: duplicate category")

    def test_order_of_problems(self):
        self.assertEqual(limits_error("BAD bad"), "line 1: bad category")
        self.assertEqual(limits_error("food 1.00", "food 0.00"), "line 2: bad amount")
        self.assertEqual(limits_error("food 1.00", "food bad"), "line 2: bad amount")

    def test_name_in_errors(self):
        with self.assertRaises(BudgetError) as cm:
            parse_limits(["food 1.00", "x"], "my limits.txt")
        self.assertEqual(str(cm.exception), "my limits.txt line 2: expected CATEGORY AMOUNT")

    def test_first_error_reported(self):
        self.assertEqual(limits_error("food 1.00", "x", "BAD 0"), "line 2: expected CATEGORY AMOUNT")


class CheckTest(unittest.TestCase):
    def entries(self, *lines):
        return parse_lines(list(lines))

    def test_over(self):
        e = self.entries("2026-03-01 -150.00 a", "2026-03-02 -60.00 a", "2026-03-03 -30.00 b",
                         "2026-03-04 -35.00 c", "2026-03-05 -30.00 d")
        self.assertEqual(check(e, {"a": 20000, "b": 2000, "c": 2500, "d": 3000, "e": 1}, "2026-03"), [
            "a over by 10.00 (spent 210.00 of 200.00)",
            "b over by 10.00 (spent 30.00 of 20.00)",
            "c over by 10.00 (spent 35.00 of 25.00)",
        ])

    def test_sorted_by_excess_then_name(self):
        e = self.entries("2026-03-01 -5.00 b", "2026-03-01 -5.00 a", "2026-03-01 -9.00 c")
        self.assertEqual(check(e, {"a": 100, "b": 100, "c": 100}, "2026-03"), [
            "c over by 8.00 (spent 9.00 of 1.00)",
            "a over by 4.00 (spent 5.00 of 1.00)",
            "b over by 4.00 (spent 5.00 of 1.00)",
        ])

    def test_exactly_at_limit_is_within(self):
        e = self.entries("2026-03-01 -2.00 a")
        self.assertEqual(check(e, {"a": 200}, "2026-03"), ["within limits"])

    def test_income_and_other_months_do_not_count(self):
        e = self.entries("2026-02-28 -500.00 a", "2026-03-01 +500.00 a", "2026-03-02 -1.00 a",
                         "2026-04-01 -500.00 a")
        self.assertEqual(check(e, {"a": 100}, "2026-03"), ["within limits"])

    def test_no_limits_or_entries(self):
        self.assertEqual(check([], {}, "2026-03"), ["within limits"])
        e = self.entries("2026-03-01 -5.00 a")
        self.assertEqual(check(e, {}, "2026-03"), ["within limits"])


class CheckCliTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, text, name):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8", newline="") as f:
            f.write(text)
        return path

    def test_march(self):
        self.assertEqual(cli("check", LIMITS, "2026-03", FIXTURE),
                         (0, "food over by 54.20 (spent 254.20 of 200.00)\n", ""))

    def test_within_limits(self):
        self.assertEqual(cli("check", LIMITS, "2026-04", FIXTURE), (0, "within limits\n", ""))
        self.assertEqual(cli("check", LIMITS, "2030-01", FIXTURE), (0, "within limits\n", ""))

    def test_several_files(self):
        self.assertEqual(cli("check", LIMITS, "2026-03", FIXTURE, EXTRA),
                         (0, "food over by 79.30 (spent 279.30 of 200.00)\n", ""))
        self.assertEqual(cli("check", LIMITS, "2026-04", FIXTURE, EXTRA),
                         (0, "fun over by 30.00 (spent 80.00 of 50.00)\n", ""))

    def test_spending_adds_up_across_files(self):
        a = self.write("2026-03-01 -30.00 food\n", "a.txt")
        b = self.write("2026-03-01 -30.00 food\n2026-03-02 +99.00 food\n", "b.txt")
        lim = self.write("food 50.00\n", "l.txt")
        self.assertEqual(cli("check", lim, "2026-03", a), (0, "within limits\n", ""))
        self.assertEqual(cli("check", lim, "2026-03", a, b),
                         (0, "food over by 10.00 (spent 60.00 of 50.00)\n", ""))

    def test_usage(self):
        for args in [("check",), ("check", LIMITS), ("check", LIMITS, "2026-03"),
                     ("check", LIMITS, "2026-13", FIXTURE), ("check", LIMITS, "2026-3", FIXTURE),
                     ("check", LIMITS, "1999-01", FIXTURE),
                     ("check", "2026-03", LIMITS)]:
            self.assertEqual(cli(*args), (1, "", USAGE + "\n"), args)
        self.assertEqual(USAGE, "usage: budget summary FILE... | budget month YYYY-MM FILE..."
                         " | budget check LIMITS YYYY-MM FILE...")

    def test_usage_comes_first(self):
        self.assertEqual(cli("check", "missing", "2026-13", "missing2"), (1, "", USAGE + "\n"))

    def test_limits_read_first(self):
        bad_budget = self.write("oops\n", "b.txt")
        bad_limits = self.write("oops\n", "l.txt")
        self.assertEqual(cli("check", bad_limits, "2026-03", bad_budget),
                         (1, "", f"error: {bad_limits} line 1: expected CATEGORY AMOUNT\n"))
        missing = os.path.join(self.dir.name, "nope.txt")
        self.assertEqual(cli("check", missing, "2026-03", bad_budget),
                         (1, "", f"error: cannot read {missing}\n"))

    def test_budget_file_errors(self):
        bad_budget = self.write("2026-01-01 +1.00 a\nbad bad bad\n", "b.txt")
        self.assertEqual(cli("check", LIMITS, "2026-03", FIXTURE, bad_budget),
                         (1, "", f"error: {bad_budget} line 2: bad date\n"))
        missing = os.path.join(self.dir.name, "nope.txt")
        self.assertEqual(cli("check", LIMITS, "2026-03", missing, bad_budget),
                         (1, "", f"error: cannot read {missing}\n"))

    def test_limits_errors_name_the_file(self):
        bad_limits = self.write("food 1.00\nfood 2.00\n", "l.txt")
        self.assertEqual(cli("check", bad_limits, "2026-03", FIXTURE),
                         (1, "", f"error: {bad_limits} line 2: duplicate category\n"))

    def test_budget_file_as_limits_file(self):
        self.assertEqual(cli("check", FIXTURE, "2026-03", LIMITS),
                         (1, "", f"error: {FIXTURE} line 2: expected CATEGORY AMOUNT\n"))

    def test_empty_limits_file(self):
        p = self.write("# none\n", "l.txt")
        self.assertEqual(cli("check", p, "2026-03", FIXTURE), (0, "within limits\n", ""))


if __name__ == "__main__":
    unittest.main()
