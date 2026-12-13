"""Command line interface."""

import sys
from typing import List, Optional

from .limits import check_report, read_limits
from .parse import BudgetError, Entry, read_budget
from .report import month_report, parse_month, summary

USAGE = ("usage: budget summary FILE... | budget month YYYY-MM FILE..."
         " | budget check LIMITS YYYY-MM FILE...")


def read_all(paths: List[str]) -> List[Entry]:
    """Read the budget files in the order named; the entries of all of them together."""
    entries: List[Entry] = []
    for path in paths:
        entries.extend(read_budget(path))
    return entries


def run(argv: List[str]) -> List[str]:
    """Run a command and return the output lines; raise BudgetError on failure."""
    if len(argv) >= 2 and argv[0] == "summary":
        return summary(read_all(argv[1:]))
    if len(argv) >= 3 and argv[0] == "month":
        ym = parse_month(argv[1])
        if ym is None:
            raise BudgetError(USAGE)
        return month_report(read_all(argv[2:]), *ym)
    if len(argv) >= 4 and argv[0] == "check":
        ym = parse_month(argv[2])
        if ym is None:
            raise BudgetError(USAGE)
        limits = read_limits(argv[1])
        return check_report(read_all(argv[3:]), limits, *ym)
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
