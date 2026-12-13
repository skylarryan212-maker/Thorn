"""Command-line interface: `summary`, `month` and `check`, each over one or more budget files."""

from __future__ import annotations

import sys
from collections.abc import Callable, Sequence

from . import ledger, report
from .limits import load_limits

USAGE = (
    "usage: budget summary FILE... | budget month YYYY-MM FILE... "
    "| budget check LIMITS YYYY-MM FILE..."
)


def main(argv: Sequence[str]) -> int:
    """Run the command in `argv` (without the program name); return the exit status."""
    if len(argv) >= 2 and argv[0] == "summary":
        paths = list(argv[1:])
        return _emit(lambda: report.summary(_load_entries(paths)))
    if len(argv) >= 3 and argv[0] == "month":
        month = ledger.parse_month(argv[1])
        if month is None:
            return _usage()
        year, month_number = month
        paths = list(argv[2:])
        return _emit(lambda: report.month(_load_entries(paths), year, month_number))
    if len(argv) >= 4 and argv[0] == "check":
        limits_path = argv[1]
        month = ledger.parse_month(argv[2])
        if month is None:
            return _usage()
        year, month_number = month
        paths = list(argv[3:])
        return _emit(lambda: _check(limits_path, paths, year, month_number))
    return _usage()


def _check(limits_path: str, paths: list[str], year: int, month_number: int) -> list[str]:
    # The limits file is named first, so it is read and checked first.
    limits = load_limits(limits_path)
    entries = _load_entries(paths)
    return report.check(entries, limits, year, month_number)


def _load_entries(paths: list[str]) -> list[ledger.Entry]:
    """Read the budget files in the order named; their entries are pooled together."""
    entries: list[ledger.Entry] = []
    for path in paths:
        entries.extend(ledger.load_file(path))
    return entries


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
