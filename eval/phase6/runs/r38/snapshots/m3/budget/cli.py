"""Command line interface."""

import re
import sys
from typing import List

from . import limits, report
from .parser import BudgetError, Entry, load

USAGE = (
    "usage: budget summary FILE... | budget month YYYY-MM FILE..."
    " | budget check LIMITS YYYY-MM FILE..."
)
_MONTH = re.compile(r"20[0-9]{2}-(0[1-9]|1[0-2])")


def load_all(paths) -> List[Entry]:
    """Load the budget files in order; the entries of all of them, file by file."""
    entries: List[Entry] = []
    for path in paths:
        entries.extend(load(path))
    return entries


def run(argv, out, err) -> int:
    """Run budget with the arguments argv (without the program name)."""
    try:
        if len(argv) >= 2 and argv[0] == "summary":
            lines = report.summary(load_all(argv[1:]))
        elif len(argv) >= 3 and argv[0] == "month" and _MONTH.fullmatch(argv[1]):
            lines = report.month(load_all(argv[2:]), argv[1])
        elif len(argv) >= 4 and argv[0] == "check" and _MONTH.fullmatch(argv[2]):
            limit_table = limits.load_limits(argv[1])
            lines = limits.check(load_all(argv[3:]), limit_table, argv[2])
        else:
            err.write(f"{USAGE}\n")
            return 1
    except BudgetError as e:
        err.write(f"error: {e}\n")
        return 1
    out.write("".join(f"{line}\n" for line in lines))
    return 0


def main() -> int:
    return run(sys.argv[1:], sys.stdout, sys.stderr)
