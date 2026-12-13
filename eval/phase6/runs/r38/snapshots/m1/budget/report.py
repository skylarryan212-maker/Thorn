"""Reports computed from parsed entries."""

from typing import List

from .parser import Entry


def format_amount(cents: int) -> str:
    """Format cents as [-]D.DD."""
    sign = "-" if cents < 0 else ""
    whole, frac = divmod(abs(cents), 100)
    return f"{sign}{whole}.{frac:02d}"


def summary(entries: List[Entry]) -> List[str]:
    income = sum(e.cents for e in entries if e.cents > 0)
    spending = -sum(e.cents for e in entries if e.cents < 0)
    return [
        f"entries {len(entries)}",
        f"income {format_amount(income)}",
        f"spending {format_amount(spending)}",
        f"balance {format_amount(income - spending)}",
    ]


def _line(name: str, cents: int) -> str:
    return f"{name:<20} {format_amount(cents):>10}"


def month(entries: List[Entry], ym: str) -> List[str]:
    totals = {}
    for e in entries:
        if e.date[:7] == ym:
            totals[e.category] = totals.get(e.category, 0) + e.cents
    lines = [_line(name, cents) for name, cents in sorted(totals.items(), key=lambda kv: (kv[1], kv[0]))]
    lines.append(_line("TOTAL", sum(totals.values())))
    return lines
