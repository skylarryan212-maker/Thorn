"""Command line handling."""

import re
import sys
from typing import List

from . import report
from .parser import BudgetError, read_file, read_limits

USAGE = ("usage: budget summary FILE | budget month FILE YYYY-MM"
         " | budget check FILE LIMITS YYYY-MM")
_MONTH = re.compile(r"(20[0-9]{2})-(0[1-9]|1[0-2])")


def run(args: List[str]) -> List[str]:
    """Run a command and return the output lines; raise BudgetError on failure."""
    if len(args) == 2 and args[0] == "summary":
        return report.summary(read_file(args[1]))
    if len(args) == 3 and args[0] == "month":
        m = _MONTH.fullmatch(args[2])
        if not m:
            raise BudgetError(USAGE)
        return report.month(read_file(args[1]), int(m.group(1)), int(m.group(2)))
    if len(args) == 4 and args[0] == "check":
        m = _MONTH.fullmatch(args[3])
        if not m:
            raise BudgetError(USAGE)
        entries = read_file(args[1])
        limits = read_limits(args[2])
        return report.check(entries, limits, int(m.group(1)), int(m.group(2)))
    raise BudgetError(USAGE)


def main(args: List[str]) -> int:
    try:
        lines = run(args)
    except BudgetError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    sys.stdout.write("".join(line + "\n" for line in lines))
    return 0
