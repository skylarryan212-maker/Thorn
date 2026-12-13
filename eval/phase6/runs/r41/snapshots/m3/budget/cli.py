"""Command-line entry point.

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

The commands work on the entries of all the budget files given.
"""

from __future__ import annotations

import sys
from typing import Sequence

from .parser import BudgetError, Entry, parse_month, read_budget, read_limits
from .report import check_lines, month_lines, summary_lines

USAGE = (
    "usage: budget summary FILE... | budget month YYYY-MM FILE... "
    "| budget check LIMITS YYYY-MM FILE..."
)


class UsageError(Exception):
    """The command line is not one of the accepted forms."""


def main(argv: Sequence[str] | None = None) -> int:
    """Run the command and return the exit status (0 or 1)."""
    args = list(sys.argv[1:] if argv is None else argv)
    try:
        lines = _run(args)
    except UsageError:
        print(USAGE, file=sys.stderr)
        return 1
    except BudgetError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    for line in lines:
        print(line)
    return 0


def _run(args: list[str]) -> list[str]:
    if len(args) >= 2 and args[0] == "summary":
        return summary_lines(_read_budgets(args[1:]))
    if len(args) >= 3 and args[0] == "month":
        month = _month_argument(args[1])
        return month_lines(_read_budgets(args[2:]), *month)
    if len(args) >= 4 and args[0] == "check":
        month = _month_argument(args[2])
        limits = read_limits(args[1])
        return check_lines(_read_budgets(args[3:]), limits, *month)
    raise UsageError()


def _month_argument(text: str) -> tuple[int, int]:
    month = parse_month(text)
    if month is None:
        raise UsageError()
    return month


def _read_budgets(paths: list[str]) -> list[Entry]:
    """Read the budget files in the order named and return all their entries."""
    entries: list[Entry] = []
    for path in paths:
        entries.extend(read_budget(path))
    return entries
