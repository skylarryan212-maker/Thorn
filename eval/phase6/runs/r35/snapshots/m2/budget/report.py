"""Reports computed from parsed entries."""

import re
from typing import Dict, List

from .parse import Entry

_MONTH_RE = re.compile(r"([0-9]{4})-([0-9]{2})")


def format_amount(cents: int) -> str:
    sign = "-" if cents < 0 else ""
    whole, frac = divmod(abs(cents), 100)
    return f"{sign}{whole}.{frac:02d}"


def parse_month(text: str):
    """Return (year, month) for YYYY-MM, or None if invalid."""
    m = _MONTH_RE.fullmatch(text)
    if not m:
        return None
    year, month = int(m.group(1)), int(m.group(2))
    if not (2000 <= year <= 2099 and 1 <= month <= 12):
        return None
    return year, month


def summary(entries: List[Entry]) -> List[str]:
    income = sum(e.cents for e in entries if e.cents > 0)
    spending = -sum(e.cents for e in entries if e.cents < 0)
    return [
        f"entries {len(entries)}",
        f"income {format_amount(income)}",
        f"spending {format_amount(spending)}",
        f"balance {format_amount(income - spending)}",
    ]


def month_report(entries: List[Entry], year: int, month: int) -> List[str]:
    totals: Dict[str, int] = {}
    for e in entries:
        if e.date.year == year and e.date.month == month:
            totals[e.category] = totals.get(e.category, 0) + e.cents
    lines = [
        f"{name:<20} {format_amount(total):>10}"
        for name, total in sorted(totals.items(), key=lambda kv: (kv[1], kv[0]))
    ]
    lines.append(f"{'TOTAL':<20} {format_amount(sum(totals.values())):>10}")
    return lines
