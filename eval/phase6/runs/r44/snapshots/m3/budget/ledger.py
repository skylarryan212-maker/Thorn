"""Reading and checking budget files.

A budget file has one entry per line, `DATE AMOUNT CATEGORY [NOTE]`. Parsing
stops at the first bad line and reports it as `line N: PROBLEM`.
"""

from __future__ import annotations

import datetime
import re
from dataclasses import dataclass


class BudgetError(Exception):
    """A problem with a budget file or a file that cannot be read."""


@dataclass(frozen=True)
class Entry:
    """One budget entry. `cents` is signed: income positive, spending negative."""

    date: datetime.date
    cents: int
    category: str
    line: int


_DATE_RE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_AMOUNT_RE = re.compile(r"([+-]?)([0-9]{1,7})\.([0-9]{2})")
_CATEGORY_RE = re.compile(r"[a-z0-9-]{1,20}")
_MONTH_RE = re.compile(r"([0-9]{4})-([0-9]{2})")
_SPACES_RE = re.compile(r" +")


def parse_date(text: str) -> datetime.date | None:
    """Return the date for `YYYY-MM-DD` with a year from 2000 to 2099, else None."""
    match = _DATE_RE.fullmatch(text)
    if match is None:
        return None
    year, month, day = (int(group) for group in match.groups())
    if not 2000 <= year <= 2099:
        return None
    try:
        return datetime.date(year, month, day)
    except ValueError:
        return None


def parse_amount(text: str) -> int | None:
    """Return the amount in cents, or None if it is malformed or zero."""
    match = _AMOUNT_RE.fullmatch(text)
    if match is None:
        return None
    sign, whole, fraction = match.groups()
    cents = int(whole) * 100 + int(fraction)
    if cents == 0:
        return None
    return -cents if sign == "-" else cents


def is_category(text: str) -> bool:
    """Return True for a category: 1 to 20 characters, each a lowercase letter, digit or `-`."""
    return _CATEGORY_RE.fullmatch(text) is not None


def parse_month(text: str) -> tuple[int, int] | None:
    """Return (year, month) for `YYYY-MM` with a year from 2000 to 2099, else None."""
    match = _MONTH_RE.fullmatch(text)
    if match is None:
        return None
    year, month = int(match.group(1)), int(match.group(2))
    if not (2000 <= year <= 2099 and 1 <= month <= 12):
        return None
    return year, month


def parse_text(text: str) -> list[Entry]:
    """Parse the text of a budget file, raising BudgetError on the first bad line."""
    entries: list[Entry] = []
    previous: datetime.date | None = None
    for number, raw in enumerate(text.split("\n"), start=1):
        line = raw.strip(" ")
        if not line or line.startswith("#"):
            continue
        fields = _SPACES_RE.split(line, maxsplit=3)
        if len(fields) < 3:
            raise BudgetError(f"line {number}: expected DATE AMOUNT CATEGORY")
        date_text, amount_text, category = fields[0], fields[1], fields[2]
        date = parse_date(date_text)
        if date is None:
            raise BudgetError(f"line {number}: bad date")
        cents = parse_amount(amount_text)
        if cents is None:
            raise BudgetError(f"line {number}: bad amount")
        if not is_category(category):
            raise BudgetError(f"line {number}: bad category")
        if previous is not None and date < previous:
            raise BudgetError(f"line {number}: out of date order")
        entries.append(Entry(date, cents, category, number))
        previous = date
    return entries


def read_text(path: str) -> str:
    """Return the text of the file at `path` (UTF-8, byte order mark ignored)."""
    try:
        with open(path, encoding="utf-8-sig") as handle:
            return handle.read()
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None


def load_file(path: str) -> list[Entry]:
    """Read and parse the budget file at `path`; errors name the file as given."""
    text = read_text(path)
    try:
        return parse_text(text)
    except BudgetError as error:
        raise BudgetError(f"{path} {error}") from None
