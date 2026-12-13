"""Reports computed from entries."""

from typing import Dict, List

from .parser import Entry


def format_amount(cents: int) -> str:
    """Format cents as e.g. 12.30 or -0.05."""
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


def month(entries: List[Entry], year: int, mon: int) -> List[str]:
    totals: Dict[str, int] = {}
    for e in entries:
        if e.date.year == year and e.date.month == mon:
            totals[e.category] = totals.get(e.category, 0) + e.cents
    rows = sorted(totals.items(), key=lambda item: (item[1], item[0]))
    rows.append(("TOTAL", sum(totals.values())))
    return [f"{name:<20} {format_amount(cents):>10}" for name, cents in rows]
