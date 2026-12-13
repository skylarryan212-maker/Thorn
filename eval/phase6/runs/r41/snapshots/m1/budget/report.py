"""Turning budget entries into the lines that the summary and month commands print."""

from __future__ import annotations

from typing import Iterable

from .parser import Entry

NAME_WIDTH = 20
AMOUNT_WIDTH = 10


def format_amount(cents: int) -> str:
    """Format cents as an amount: at least one digit before the point, two after, '-' if negative."""
    sign = "-" if cents < 0 else ""
    whole, fraction = divmod(abs(cents), 100)
    return f"{sign}{whole}.{fraction:02d}"


def summary_lines(entries: Iterable[Entry]) -> list[str]:
    """The lines of ``budget summary``."""
    entries = list(entries)
    income = sum(entry.cents for entry in entries if entry.cents > 0)
    spending = -sum(entry.cents for entry in entries if entry.cents < 0)
    return [
        f"entries {len(entries)}",
        f"income {format_amount(income)}",
        f"spending {format_amount(spending)}",
        f"balance {format_amount(income - spending)}",
    ]


def month_lines(entries: Iterable[Entry], year: int, month: int) -> list[str]:
    """The lines of ``budget month``: each category's total, lowest first, then TOTAL."""
    totals: dict[str, int] = {}
    for entry in entries:
        if entry.day.year == year and entry.day.month == month:
            totals[entry.category] = totals.get(entry.category, 0) + entry.cents
    ordered = sorted(totals.items(), key=lambda item: (item[1], item[0]))
    lines = [_line(name, cents) for name, cents in ordered]
    lines.append(_line("TOTAL", sum(totals.values())))
    return lines


def _line(name: str, cents: int) -> str:
    return f"{name:<{NAME_WIDTH}} {format_amount(cents):>{AMOUNT_WIDTH}}"
