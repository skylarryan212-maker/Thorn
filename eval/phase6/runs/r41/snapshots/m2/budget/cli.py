"""Command-line entry point.

    budget summary FILE
    budget month FILE YYYY-MM
    budget check FILE LIMITS YYYY-MM
"""

from __future__ import annotations

import sys
from typing import Sequence

from .parser import BudgetError, parse_month, read_budget, read_limits
from .report import check_lines, month_lines, summary_lines

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM"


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
    if len(args) == 2 and args[0] == "summary":
        return summary_lines(read_budget(args[1]))
    if len(args) == 3 and args[0] == "month":
        month = _month_argument(args[2])
        return month_lines(read_budget(args[1]), *month)
    if len(args) == 4 and args[0] == "check":
        month = _month_argument(args[3])
        entries = read_budget(args[1])
        limits = read_limits(args[2])
        return check_lines(entries, limits, *month)
    raise UsageError()


def _month_argument(text: str) -> tuple[int, int]:
    month = parse_month(text)
    if month is None:
        raise UsageError()
    return month
