"""Reading spending limits.

A limits file has one limit per line, `CATEGORY AMOUNT`. Parsing stops at the first bad line and
reports it as `limits line N: PROBLEM`.
"""

from __future__ import annotations

import re

from .ledger import BudgetError, is_category, parse_amount, read_text

_SPACES_RE = re.compile(r" +")


def parse_limit_amount(text: str) -> int | None:
    """Return an unsigned limit in cents, or None if it has a sign, is malformed or is zero."""
    if text.startswith(("+", "-")):
        return None
    return parse_amount(text)


def parse_limits_text(text: str) -> dict[str, int]:
    """Parse the text of a limits file into {category: limit in cents}."""
    limits: dict[str, int] = {}
    for number, raw in enumerate(text.split("\n"), start=1):
        line = raw.strip(" ")
        if not line or line.startswith("#"):
            continue
        fields = _SPACES_RE.split(line)
        if len(fields) != 2:
            raise BudgetError(f"limits line {number}: expected CATEGORY AMOUNT")
        category, amount_text = fields
        if not is_category(category):
            raise BudgetError(f"limits line {number}: bad category")
        cents = parse_limit_amount(amount_text)
        if cents is None:
            raise BudgetError(f"limits line {number}: bad amount")
        if category in limits:
            raise BudgetError(f"limits line {number}: duplicate category")
        limits[category] = cents
    return limits


def load_limits(path: str) -> dict[str, int]:
    """Read and parse the limits file at `path`; errors name the file as given."""
    text = read_text(path)
    try:
        return parse_limits_text(text)
    except BudgetError as error:
        raise BudgetError(f"{path} {error}") from None
