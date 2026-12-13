"""Turning budget entries into the lines that `summary` and `month` print."""

from __future__ import annotations

from collections.abc import Iterable, Mapping

from .ledger import Entry


def format_amount(cents: int) -> str:
    """Format cents as `[-]D.DD`: at least one digit before the point, two after."""
    sign = "-" if cents < 0 else ""
    whole, fraction = divmod(abs(cents), 100)
    return f"{sign}{whole}.{fraction:02d}"


def summary(entries: Iterable[Entry]) -> list[str]:
    """Lines for the whole file: entry count, income, spending and balance."""
    entries = list(entries)
    income = sum(entry.cents for entry in entries if entry.cents > 0)
    spending = -sum(entry.cents for entry in entries if entry.cents < 0)
    return [
        f"entries {len(entries)}",
        f"income {format_amount(income)}",
        f"spending {format_amount(spending)}",
        f"balance {format_amount(income - spending)}",
    ]


def month(entries: Iterable[Entry], year: int, month_number: int) -> list[str]:
    """Lines for one month: each category's total, lowest first, then TOTAL."""
    totals: dict[str, int] = {}
    for entry in entries:
        if entry.date.year == year and entry.date.month == month_number:
            totals[entry.category] = totals.get(entry.category, 0) + entry.cents
    rows = sorted(totals.items(), key=lambda item: (item[1], item[0]))
    lines = [f"{name:<20} {format_amount(total):>10}" for name, total in rows]
    grand_total = sum(totals.values())
    lines.append(f"{'TOTAL':<20} {format_amount(grand_total):>10}")
    return lines


def check(
    entries: Iterable[Entry], limits: Mapping[str, int], year: int, month_number: int
) -> list[str]:
    """Lines for each category whose spending in the month is over its limit.

    Spending is the sum of a category's negative amounts, without the sign. Categories without a
    limit are not checked. Largest excess first, equal excesses by name.
    """
    spent: dict[str, int] = {}
    for entry in entries:
        if entry.date.year == year and entry.date.month == month_number and entry.cents < 0:
            spent[entry.category] = spent.get(entry.category, 0) - entry.cents
    over = []
    for category, limit in limits.items():
        amount = spent.get(category, 0)
        if amount > limit:
            over.append((amount - limit, category, amount, limit))
    if not over:
        return ["within limits"]
    over.sort(key=lambda row: (-row[0], row[1]))
    return [
        f"{category} over by {format_amount(excess)} "
        f"(spent {format_amount(amount)} of {format_amount(limit)})"
        for excess, category, amount, limit in over
    ]
