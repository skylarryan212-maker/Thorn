"""Reading and validating budget files."""

import datetime
import re
from typing import List, NamedTuple

_DATE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_AMOUNT = re.compile(r"([+-]?)([0-9]{1,7})\.([0-9]{2})")
_CATEGORY = re.compile(r"[a-z0-9-]{1,20}")


class BudgetError(Exception):
    """A problem with the input; the message is what is shown to the user."""


class Entry(NamedTuple):
    date: datetime.date
    cents: int  # negative for spending
    category: str


def parse_date(text: str):
    """Return the date for YYYY-MM-DD (year 2000-2099), or None."""
    m = _DATE.fullmatch(text)
    if not m or not 2000 <= int(m.group(1)) <= 2099:
        return None
    try:
        return datetime.date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
    except ValueError:
        return None


def parse_amount(text: str):
    """Return the amount in cents (signed), or None if not a valid amount."""
    m = _AMOUNT.fullmatch(text)
    if not m:
        return None
    cents = int(m.group(2)) * 100 + int(m.group(3))
    if cents == 0:
        return None
    return -cents if m.group(1) == "-" else cents


def parse_text(text: str) -> List[Entry]:
    """Parse the contents of a budget file; raise BudgetError on the first bad line."""
    entries: List[Entry] = []
    previous = None
    for number, line in enumerate(text.split("\n"), 1):
        if line.endswith("\r"):
            line = line[:-1]
        fields = [f for f in line.split(" ") if f]
        if not fields or fields[0].startswith("#"):
            continue
        if len(fields) < 3:
            raise BudgetError(f"line {number}: expected DATE AMOUNT CATEGORY")
        date = parse_date(fields[0])
        if date is None:
            raise BudgetError(f"line {number}: bad date")
        cents = parse_amount(fields[1])
        if cents is None:
            raise BudgetError(f"line {number}: bad amount")
        if not _CATEGORY.fullmatch(fields[2]):
            raise BudgetError(f"line {number}: bad category")
        if previous is not None and date < previous:
            raise BudgetError(f"line {number}: out of date order")
        previous = date
        entries.append(Entry(date, cents, fields[2]))
    return entries


def read_file(path: str) -> List[Entry]:
    """Read and parse a budget file."""
    try:
        with open(path, "rb") as f:
            text = f.read().decode("utf-8")
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None
    return parse_text(text)
