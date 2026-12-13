import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import driver_report, summary, table, tyres_report
from .stats import standings, tyre_standings

USAGE = (
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
    "| laps driver FILE DRIVER | laps tyres FILE"
)
OPTION = "--min-laps"
MIN_LAPS = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output."""
    match argv:
        case ["summary", *rest]:
            min_laps, path = filter_args(rest)
            return summary(Path(path).name, standings(load(path), min_laps))
        case ["table", *rest]:
            min_laps, path = filter_args(rest)
            return table(standings(load(path), min_laps))
        case ["driver" | "car", path, driver]:  # "car" is an older name for "driver"
            return driver_report(load(path), driver)
        case ["tyres", path]:
            return tyres_report(tyre_standings(load(path)))
        case _:
            raise LapsError(USAGE)


def filter_args(args: list[str]) -> tuple[int, str]:
    """Split the arguments after a command, [--min-laps N] FILE, into N and FILE.

    Without the option, N is 1, so every driver is included. The option's name is
    not accepted as a file name.
    """
    match args:
        case [path] if path != OPTION:
            return 1, path
        case ["--min-laps", count, path] if path != OPTION and is_count(count):
            return int(count), path
        case _:
            raise LapsError(USAGE)


def is_count(text: str) -> bool:
    """A whole number from 1, written with 1 to 9 digits."""
    return MIN_LAPS.fullmatch(text) is not None and int(text) >= 1


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
