"""Parsing and validation of budget files."""

import datetime
import re
from typing import List, NamedTuple


class Entry(NamedTuple):
    date: str  # YYYY-MM-DD
    cents: int  # signed; negative is spending
    category: str


class BudgetError(Exception):
    """A budget file that breaks the rules, or cannot be read."""


_DATE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_AMOUNT = re.compile(r"([+-]?)([0-9]{1,7})\.([0-9]{2})")
CATEGORY = re.compile(r"[a-z0-9-]{1,20}")


def _valid_date(text: str) -> bool:
    m = _DATE.fullmatch(text)
    if not m:
        return False
    year, month, day = (int(g) for g in m.groups())
    if not 2000 <= year <= 2099:
        return False
    try:
        datetime.date(year, month, day)
    except ValueError:
        return False
    return True


def parse_amount(text: str, signed: bool = True):
    """Return the amount in cents, or None if the amount is invalid."""
    m = _AMOUNT.fullmatch(text)
    if not m:
        return None
    sign, whole, frac = m.groups()
    if sign and not signed:
        return None
    cents = int(whole) * 100 + int(frac)
    if cents == 0:
        return None
    return -cents if sign == "-" else cents


def parse_lines(lines, name: str = "") -> List[Entry]:
    """Parse the lines of a budget file; raise BudgetError on the first bad line.

    Errors are reported as "NAME line N: PROBLEM" (without NAME if it is empty).
    """
    entries: List[Entry] = []
    for number, line in enumerate(lines, 1):
        fields = [f for f in line.rstrip("\r\n").split(" ") if f]
        if not fields or fields[0].startswith("#"):
            continue

        def fail(problem: str) -> BudgetError:
            return BudgetError(f"{name + ' ' if name else ''}line {number}: {problem}")

        if len(fields) < 3:
            raise fail("expected DATE AMOUNT CATEGORY")
        date, amount, category = fields[:3]
        if not _valid_date(date):
            raise fail("bad date")
        cents = parse_amount(amount)
        if cents is None:
            raise fail("bad amount")
        if not CATEGORY.fullmatch(category):
            raise fail("bad category")
        if entries and date < entries[-1].date:
            raise fail("out of date order")
        entries.append(Entry(date, cents, category))
    return entries


def load(path: str) -> List[Entry]:
    """Read and parse a budget file."""
    return parse_lines(read_lines(path), path)


def read_lines(path: str) -> List[str]:
    """Read a UTF-8 text file as lines; raise BudgetError if it cannot be read."""
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except (OSError, ValueError):
        raise BudgetError(f"cannot read {path}") from None
    # Split on \n only (a trailing \r is removed per line), so odd characters
    # such as form feeds never start a new line.
    return text.split("\n") if text else []
