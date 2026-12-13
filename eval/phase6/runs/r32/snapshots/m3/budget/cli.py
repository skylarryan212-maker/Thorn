"""Command line handling."""

import re
import sys
from typing import List

from . import report
from .parser import BudgetError, Entry, read_file, read_limits

USAGE = ("usage: budget summary FILE... | budget month YYYY-MM FILE..."
         " | budget check LIMITS YYYY-MM FILE...")
_MONTH = re.compile(r"(20[0-9]{2})-(0[1-9]|1[0-2])")


def _month(text: str):
    m = _MONTH.fullmatch(text)
    if not m:
        raise BudgetError(USAGE)
    return int(m.group(1)), int(m.group(2))


def _read_all(paths: List[str]) -> List[Entry]:
    """Read the budget files in the order given; the entries of all of them together."""
    entries: List[Entry] = []
    for path in paths:
        entries.extend(read_file(path))
    return entries


def run(args: List[str]) -> List[str]:
    """Run a command and return the output lines; raise BudgetError on failure."""
    if len(args) >= 2 and args[0] == "summary":
        return report.summary(_read_all(args[1:]))
    if len(args) >= 3 and args[0] == "month":
        year, mon = _month(args[1])
        return report.month(_read_all(args[2:]), year, mon)
    if len(args) >= 4 and args[0] == "check":
        year, mon = _month(args[2])
        limits = read_limits(args[1])
        return report.check(_read_all(args[3:]), limits, year, mon)
    raise BudgetError(USAGE)


def main(args: List[str]) -> int:
    try:
        lines = run(args)
    except BudgetError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    sys.stdout.write("".join(line + "\n" for line in lines))
    return 0
