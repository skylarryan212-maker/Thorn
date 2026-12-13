import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import car_report, summary, table
from .stats import standings

USAGE = (
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
    "| laps car FILE CAR"
)
MIN_LAPS = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output."""
    match argv:
        case ["summary", *rest]:
            min_laps, path = split_options(rest)
            return summary(Path(path).name, standings(load(path), min_laps))
        case ["table", *rest]:
            min_laps, path = split_options(rest)
            return table(standings(load(path), min_laps))
        case ["car", path, car]:
            return car_report(load(path), car)
        case _:
            raise LapsError(USAGE)


def split_options(args: list[str]) -> tuple[int, str]:
    """Split `[--min-laps N] FILE` into the minimum lap count and the file."""
    match args:
        case [path]:
            return 1, path
        case ["--min-laps", n, path] if MIN_LAPS.fullmatch(n) and int(n) >= 1:
            return int(n), path
        case _:
            raise LapsError(USAGE)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
