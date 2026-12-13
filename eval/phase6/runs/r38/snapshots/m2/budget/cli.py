"""Command line interface."""

import re
import sys

from . import limits, report
from .parser import BudgetError, load

USAGE = (
    "usage: budget summary FILE | budget month FILE YYYY-MM"
    " | budget check FILE LIMITS YYYY-MM"
)
_MONTH = re.compile(r"20[0-9]{2}-(0[1-9]|1[0-2])")


def run(argv, out, err) -> int:
    """Run budget with the arguments argv (without the program name)."""
    try:
        if len(argv) == 2 and argv[0] == "summary":
            lines = report.summary(load(argv[1]))
        elif len(argv) == 3 and argv[0] == "month" and _MONTH.fullmatch(argv[2]):
            lines = report.month(load(argv[1]), argv[2])
        elif len(argv) == 4 and argv[0] == "check" and _MONTH.fullmatch(argv[3]):
            entries = load(argv[1])
            lines = limits.check(entries, limits.load_limits(argv[2]), argv[3])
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
