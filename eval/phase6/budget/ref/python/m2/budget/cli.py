from pathlib import Path

from .entries import parse_entries
from .limits import parse_limits
from .model import BudgetError, Entry, valid_month
from .report import check, month, summary

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM"


def run(argv: list[str]) -> str:
    match argv:
        case ["summary", path]:
            return summary(load(path))
        case ["month", path, which] if valid_month(which):
            return month(load(path), which)
        case ["check", path, limits_path, which] if valid_month(which):
            entries = load(path)
            return check(entries, parse_limits(read(limits_path)), which)
        case _:
            raise BudgetError(USAGE)


def load(path: str) -> list[Entry]:
    return parse_entries(read(path))


def read(path: str) -> str:
    try:
        return Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None
