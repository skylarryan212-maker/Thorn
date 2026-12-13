"""Command-line interface: `budget summary FILE` and `budget month FILE YYYY-MM`."""

from __future__ import annotations

import sys
from collections.abc import Callable, Sequence

from . import ledger, report

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM"


def main(argv: Sequence[str]) -> int:
    """Run the command in `argv` (without the program name); return the exit status."""
    if len(argv) == 2 and argv[0] == "summary":
        path = argv[1]
        return _run(path, report.summary)
    if len(argv) == 3 and argv[0] == "month":
        path, text = argv[1], argv[2]
        month = ledger.parse_month(text)
        if month is None:
            return _usage()
        year, month_number = month
        return _run(path, lambda entries: report.month(entries, year, month_number))
    return _usage()


def _run(path: str, render: Callable[[list[ledger.Entry]], list[str]]) -> int:
    try:
        entries = ledger.load_file(path)
    except ledger.BudgetError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    for line in render(entries):
        print(line)
    return 0


def _usage() -> int:
    print(USAGE, file=sys.stderr)
    return 1
