"""Parsing of limits files and the spending check."""

from typing import Dict, List

from .report import format_amount
from .parser import BudgetError, CATEGORY, Entry, parse_amount, read_lines


def parse_limits(lines, name: str = "") -> Dict[str, int]:
    """Parse the lines of a limits file into {category: limit in cents}."""
    limits: Dict[str, int] = {}
    for number, line in enumerate(lines, 1):
        fields = [f for f in line.rstrip("\r\n").split(" ") if f]
        if not fields or fields[0].startswith("#"):
            continue

        def fail(problem: str) -> BudgetError:
            return BudgetError(f"{name + ' ' if name else ''}line {number}: {problem}")

        if len(fields) != 2:
            raise fail("expected CATEGORY AMOUNT")
        category, amount = fields
        if not CATEGORY.fullmatch(category):
            raise fail("bad category")
        cents = parse_amount(amount, signed=False)
        if cents is None:
            raise fail("bad amount")
        if category in limits:
            raise fail("duplicate category")
        limits[category] = cents
    return limits


def load_limits(path: str) -> Dict[str, int]:
    """Read and parse a limits file."""
    return parse_limits(read_lines(path), path)


def check(entries: List[Entry], limits: Dict[str, int], ym: str) -> List[str]:
    """Report the categories whose spending in month ym is over their limit."""
    spent: Dict[str, int] = {}
    for e in entries:
        if e.cents < 0 and e.date[:7] == ym:
            spent[e.category] = spent.get(e.category, 0) - e.cents
    over = [(spent[c] - limit, c) for c, limit in limits.items() if spent.get(c, 0) > limit]
    over.sort(key=lambda t: (-t[0], t[1]))
    if not over:
        return ["within limits"]
    return [
        f"{c} over by {format_amount(excess)} "
        f"(spent {format_amount(spent[c])} of {format_amount(limits[c])})"
        for excess, c in over
    ]
