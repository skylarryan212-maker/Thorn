import re
from dataclasses import dataclass

CATEGORY = re.compile(r"[a-z0-9-]{1,20}")
AMOUNT = re.compile(r"([+-]?)([0-9]{1,7})\.([0-9]{2})")
DATE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
MONTH = re.compile(r"([0-9]{4})-([0-9]{2})")


class BudgetError(Exception):
    """A problem with the command line or an input file."""


@dataclass(frozen=True)
class Entry:
    date: str
    cents: int
    category: str


def valid_date(text: str) -> bool:
    m = DATE.fullmatch(text)
    if not m:
        return False
    year, month, day = (int(g) for g in m.groups())
    if not 2000 <= year <= 2099 or not 1 <= month <= 12:
        return False
    days = [31, 29 if year % 4 == 0 else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    return 1 <= day <= days[month - 1]


def valid_month(text: str) -> bool:
    m = MONTH.fullmatch(text)
    return bool(m) and 2000 <= int(m.group(1)) <= 2099 and 1 <= int(m.group(2)) <= 12


def parse_cents(text: str) -> int | None:
    m = AMOUNT.fullmatch(text)
    if not m:
        return None
    cents = int(m.group(2)) * 100 + int(m.group(3))
    return -cents if m.group(1) == "-" else cents


def money(cents: int) -> str:
    sign = "-" if cents < 0 else ""
    return f"{sign}{abs(cents) // 100}.{abs(cents) % 100:02}"
