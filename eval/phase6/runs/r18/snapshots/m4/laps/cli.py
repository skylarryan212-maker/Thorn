import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import driver_report, summary, table, tyres
from .stats import standings, tyre_stats

USAGE = (
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
    "| laps driver FILE DRIVER | laps tyres FILE"
)
OPTION = "--min-laps"
COUNT = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output."""
    match argv:
        case ["summary", path] if path != OPTION:
            return summary(Path(path).name, standings(load(path)))
        case ["summary", "--min-laps", count, path]:
            return summary(Path(path).name, standings(load(path), min_laps(count)))
        case ["table", path] if path != OPTION:
            return table(standings(load(path)))
        case ["table", "--min-laps", count, path]:
            return table(standings(load(path), min_laps(count)))
        case ["driver" | "car", path, driver]:
            return driver_report(load(path), driver)
        case ["tyres", path]:
            return tyres(tyre_stats(load(path)))
        case _:
            raise LapsError(USAGE)


def min_laps(text: str) -> int:
    """Parse the argument of --min-laps: a whole number from 1, 1 to 9 digits."""
    if not COUNT.fullmatch(text) or int(text) < 1:
        raise LapsError(USAGE)
    return int(text)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
