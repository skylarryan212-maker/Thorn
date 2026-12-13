"""Reading and checking budget files and limits files.

A budget file has one entry per line, ``DATE AMOUNT CATEGORY [NOTE]``, with
fields separated by spaces. A limits file has one limit per line,
``CATEGORY AMOUNT``. Blank lines and lines whose first field starts with ``#``
are ignored in both. See README.md for the full rules.

Errors name the file they are in: ``PATH line N: PROBLEM``.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from datetime import date
from typing import Iterable

_DATE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_AMOUNT = re.compile(r"([+-]?)([0-9]{1,7})\.([0-9]{2})")
_UNSIGNED_AMOUNT = re.compile(r"([0-9]{1,7})\.([0-9]{2})")
_CATEGORY = re.compile(r"[a-z0-9-]{1,20}")
_MONTH = re.compile(r"([0-9]{4})-([0-9]{2})")


class BudgetError(Exception):
    """A problem reported to the user as ``error: MESSAGE``."""


@dataclass(frozen=True)
class Entry:
    """One budget entry. ``cents`` is positive for income, negative for spending."""

    day: date
    cents: int
    category: str


def read_budget(path: str) -> list[Entry]:
    """Read and check the budget file at ``path``.

    Raises BudgetError if the file cannot be read or any line is invalid.
    """
    return parse_lines(_read_lines(path), path)


def parse_lines(lines: Iterable[str], source: str = "") -> list[Entry]:
    """Check the lines of a budget file and return its entries in order.

    The first line is line 1. ``source`` names the file in error messages.
    Raises BudgetError for the first invalid line. Dates are checked for order
    within these lines only.
    """
    entries: list[Entry] = []
    for number, fields in _fields_of(lines):
        previous = entries[-1].day if entries else None
        entries.append(_parse_entry(fields, number, previous, source))
    return entries


def read_limits(path: str) -> dict[str, int]:
    """Read and check the limits file at ``path``; return cents per category.

    Raises BudgetError if the file cannot be read or any line is invalid.
    """
    return parse_limits(_read_lines(path), path)


def parse_limits(lines: Iterable[str], source: str = "") -> dict[str, int]:
    """Check the lines of a limits file and return the limit in cents for each category."""
    limits: dict[str, int] = {}
    for number, fields in _fields_of(lines):
        if len(fields) != 2:
            raise _bad(source, number, "expected CATEGORY AMOUNT")
        category, amount = fields
        if _CATEGORY.fullmatch(category) is None:
            raise _bad(source, number, "bad category")
        cents = _parse_limit_amount(amount)
        if cents is None:
            raise _bad(source, number, "bad amount")
        if category in limits:
            raise _bad(source, number, "duplicate category")
        limits[category] = cents
    return limits


def parse_month(text: str) -> tuple[int, int] | None:
    """Return (year, month) for ``YYYY-MM`` with year 2000-2099, or None."""
    match = _MONTH.fullmatch(text)
    if match is None:
        return None
    year, month = int(match.group(1)), int(match.group(2))
    if not 2000 <= year <= 2099 or not 1 <= month <= 12:
        return None
    return year, month


def _read_lines(path: str) -> list[str]:
    try:
        with open(path, encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None
    return text.split("\n")


def _fields_of(lines: Iterable[str]) -> Iterable[tuple[int, list[str]]]:
    """Yield (line number, fields) for each line that is not blank or a comment."""
    for number, line in enumerate(lines, start=1):
        if line.strip() == "":
            continue
        fields = [field for field in line.split(" ") if field]
        if fields[0].startswith("#"):
            continue
        yield number, fields


def _bad(source: str, number: int, problem: str) -> BudgetError:
    where = f"{source} " if source else ""
    return BudgetError(f"{where}line {number}: {problem}")


def _parse_entry(
    fields: list[str], number: int, previous: date | None, source: str
) -> Entry:
    if len(fields) < 3:
        raise _bad(source, number, "expected DATE AMOUNT CATEGORY")
    day = _parse_date(fields[0])
    if day is None:
        raise _bad(source, number, "bad date")
    cents = _parse_amount(fields[1])
    if cents is None:
        raise _bad(source, number, "bad amount")
    category = fields[2]
    if _CATEGORY.fullmatch(category) is None:
        raise _bad(source, number, "bad category")
    if previous is not None and day < previous:
        raise _bad(source, number, "out of date order")
    # Anything after the category is a note; budget ignores it.
    return Entry(day, cents, category)


def _parse_date(text: str) -> date | None:
    match = _DATE.fullmatch(text)
    if match is None:
        return None
    year, month, day = (int(part) for part in match.groups())
    if not 2000 <= year <= 2099:
        return None
    try:
        return date(year, month, day)
    except ValueError:
        return None


def _parse_amount(text: str) -> int | None:
    match = _AMOUNT.fullmatch(text)
    if match is None:
        return None
    sign, whole, fraction = match.groups()
    value = int(whole) * 100 + int(fraction)
    if value == 0:
        return None
    return -value if sign == "-" else value


def _parse_limit_amount(text: str) -> int | None:
    match = _UNSIGNED_AMOUNT.fullmatch(text)
    if match is None:
        return None
    whole, fraction = match.groups()
    value = int(whole) * 100 + int(fraction)
    return value if value != 0 else None
