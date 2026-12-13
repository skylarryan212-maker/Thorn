from pathlib import Path

from .entries import parse_entries
from .limits import parse_limits
from .model import BudgetError, Entry, valid_month
from .report import check, month, summary

USAGE = (
    "usage: budget summary FILE... | budget month YYYY-MM FILE..."
    " | budget check LIMITS YYYY-MM FILE..."
)


def run(argv: list[str]) -> str:
    match argv:
        case ["summary", *paths] if paths:
            return summary(load(paths))
        case ["month", which, *paths] if paths and valid_month(which):
            return month(load(paths), which)
        case ["check", limits_path, which, *paths] if paths and valid_month(which):
            limits = parse_limits(read(limits_path), limits_path)
            return check(load(paths), limits, which)
        case _:
            raise BudgetError(USAGE)


def load(paths: list[str]) -> list[Entry]:
    return [entry for path in paths for entry in parse_entries(read(path), path)]


def read(path: str) -> str:
    try:
        return Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None
