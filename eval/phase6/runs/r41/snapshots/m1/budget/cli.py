"""Command-line entry point: ``budget summary FILE`` and ``budget month FILE YYYY-MM``."""

from __future__ import annotations

import sys
from typing import Sequence

from .parser import BudgetError, parse_month, read_budget
from .report import month_lines, summary_lines

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM"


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
        month = parse_month(args[2])
        if month is None:
            raise UsageError()
        year, number = month
        return month_lines(read_budget(args[1]), year, number)
    raise UsageError()
