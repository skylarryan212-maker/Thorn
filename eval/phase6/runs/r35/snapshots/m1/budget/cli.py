"""Command line interface."""

import sys
from typing import List, Optional

from .parse import BudgetError, read_budget
from .report import month_report, parse_month, summary

USAGE = "usage: budget summary FILE | budget month FILE YYYY-MM"


def run(argv: List[str]) -> List[str]:
    """Run a command and return the output lines; raise BudgetError on failure."""
    if len(argv) == 2 and argv[0] == "summary":
        return summary(read_budget(argv[1]))
    if len(argv) == 3 and argv[0] == "month":
        ym = parse_month(argv[2])
        if ym is None:
            raise BudgetError(USAGE)
        return month_report(read_budget(argv[1]), *ym)
    raise BudgetError(USAGE)


def main(argv: Optional[List[str]] = None) -> int:
    if argv is None:
        argv = sys.argv[1:]
    try:
        lines = run(argv)
    except BudgetError as e:
        message = str(e)
        if message != USAGE:
            message = f"error: {message}"
        print(message, file=sys.stderr)
        return 1
    sys.stdout.write("".join(line + "\n" for line in lines))
    return 0
