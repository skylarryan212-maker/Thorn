"""Spending limits files and the check report."""

import re
from typing import Dict, List

from .parse import _CATEGORY_RE, BudgetError, Entry, read_lines
from .report import format_amount

_LIMIT_RE = re.compile(r"([0-9]{1,7})\.([0-9]{2})")


def parse_limits(lines, path: str) -> Dict[str, int]:
    """Parse the lines of the limits file named path into {category: cents}."""
    limits: Dict[str, int] = {}
    for number, line in enumerate(lines, 1):
        fields = [f for f in line.rstrip("\r\n").split(" ") if f]
        if not fields or fields[0].startswith("#"):
            continue

        def fail(problem: str) -> BudgetError:
            return BudgetError(f"{path} line {number}: {problem}")

        if len(fields) != 2:
            raise fail("expected CATEGORY AMOUNT")
        category, amount = fields
        if not _CATEGORY_RE.fullmatch(category):
            raise fail("bad category")
        m = _LIMIT_RE.fullmatch(amount)
        cents = int(m.group(1)) * 100 + int(m.group(2)) if m else 0
        if cents == 0:
            raise fail("bad amount")
        if category in limits:
            raise fail("duplicate category")
        limits[category] = cents
    return limits


def read_limits(path: str) -> Dict[str, int]:
    """Read and parse a limits file."""
    return parse_limits(read_lines(path), path)


def check_report(entries: List[Entry], limits: Dict[str, int],
                 year: int, month: int) -> List[str]:
    spent: Dict[str, int] = {}
    for e in entries:
        if e.cents < 0 and e.date.year == year and e.date.month == month:
            spent[e.category] = spent.get(e.category, 0) - e.cents
    over = [(spent[c] - limit, c) for c, limit in limits.items()
            if spent.get(c, 0) > limit]
    over.sort(key=lambda x: (-x[0], x[1]))
    lines = [
        f"{c} over by {format_amount(excess)} "
        f"(spent {format_amount(spent[c])} of {format_amount(limits[c])})"
        for excess, c in over
    ]
    return lines or ["within limits"]
