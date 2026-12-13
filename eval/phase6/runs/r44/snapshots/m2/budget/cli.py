"""Command-line interface: `summary`, `month` and `check`."""

from __future__ import annotations

import sys
from collections.abc import Callable, Sequence

from . import ledger, report
from .limits import load_limits

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM"


def main(argv: Sequence[str]) -> int:
    """Run the command in `argv` (without the program name); return the exit status."""
    if len(argv) == 2 and argv[0] == "summary":
        path = argv[1]
        return _emit(lambda: report.summary(ledger.load_file(path)))
    if len(argv) == 3 and argv[0] == "month":
        path, text = argv[1], argv[2]
        month = ledger.parse_month(text)
        if month is None:
            return _usage()
        year, month_number = month
        return _emit(lambda: report.month(ledger.load_file(path), year, month_number))
    if len(argv) == 4 and argv[0] == "check":
        path, limits_path, text = argv[1], argv[2], argv[3]
        month = ledger.parse_month(text)
        if month is None:
            return _usage()
        year, month_number = month
        return _emit(lambda: _check(path, limits_path, year, month_number))
    return _usage()


def _check(path: str, limits_path: str, year: int, month_number: int) -> list[str]:
    entries = ledger.load_file(path)
    limits = load_limits(limits_path)
    return report.check(entries, limits, year, month_number)


def _emit(build: Callable[[], list[str]]) -> int:
    try:
        lines = build()
    except ledger.BudgetError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    for line in lines:
        print(line)
    return 0


def _usage() -> int:
    print(USAGE, file=sys.stderr)
    return 1
