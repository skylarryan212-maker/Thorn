from pathlib import Path

from .entries import parse_entries
from .model import BudgetError, Entry, valid_month
from .report import month, summary

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM"


def run(argv: list[str]) -> str:
    match argv:
        case ["summary", path]:
            return summary(load(path))
        case ["month", path, which] if valid_month(which):
            return month(load(path), which)
        case _:
            raise BudgetError(USAGE)


def load(path: str) -> list[Entry]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise BudgetError(f"cannot read {path}") from None
    return parse_entries(text)
