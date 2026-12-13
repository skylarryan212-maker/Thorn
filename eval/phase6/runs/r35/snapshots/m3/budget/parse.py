"""Parsing and validation of budget files."""

import datetime
import re
from typing import List, NamedTuple

_DATE_RE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_AMOUNT_RE = re.compile(r"([+-]?)([0-9]{1,7})\.([0-9]{2})")
_CATEGORY_RE = re.compile(r"[a-z0-9-]{1,20}")


class BudgetError(Exception):
    """A problem with the budget file or the command line."""


class Entry(NamedTuple):
    date: datetime.date
    cents: int  # negative for spending, positive for income
    category: str


def parse_date(text: str):
    """Return the date for YYYY-MM-DD (year 2000-2099), or None."""
    m = _DATE_RE.fullmatch(text)
    if not m:
        return None
    year, month, day = (int(g) for g in m.groups())
    if not 2000 <= year <= 2099:
        return None
    try:
        return datetime.date(year, month, day)
    except ValueError:
        return None


def parse_amount(text: str):
    """Return the amount in cents, or None if text is not a valid amount."""
    m = _AMOUNT_RE.fullmatch(text)
    if not m:
        return None
    sign, whole, frac = m.groups()
    cents = int(whole) * 100 + int(frac)
    if cents == 0:
        return None
    return -cents if sign == "-" else cents


def parse_lines(lines, path: str) -> List[Entry]:
    """Parse the lines of the budget file named path (as given on the command line).

    Raise BudgetError "PATH line N: PROBLEM" on the first bad line.
    """
    entries: List[Entry] = []
    for number, line in enumerate(lines, 1):
        fields = [f for f in line.rstrip("\r\n").split(" ") if f]
        if not fields or fields[0].startswith("#"):
            continue

        def fail(problem: str) -> BudgetError:
            return BudgetError(f"{path} line {number}: {problem}")

        if len(fields) < 3:
            raise fail("expected DATE AMOUNT CATEGORY")
        date = parse_date(fields[0])
        if date is None:
            raise fail("bad date")
        cents = parse_amount(fields[1])
        if cents is None:
            raise fail("bad amount")
        if not _CATEGORY_RE.fullmatch(fields[2]):
            raise fail("bad category")
        if entries and date < entries[-1].date:
            raise fail("out of date order")
        entries.append(Entry(date, cents, fields[2]))
    return entries


def read_lines(path: str) -> List[str]:
    """Read a text file as UTF-8 lines; raise BudgetError if it cannot be read."""
    try:
        with open(path, encoding="utf-8") as f:
            return list(f)
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None


def read_budget(path: str) -> List[Entry]:
    """Read and parse a budget file."""
    return parse_lines(read_lines(path), path)
