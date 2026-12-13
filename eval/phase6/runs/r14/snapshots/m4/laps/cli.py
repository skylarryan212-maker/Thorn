import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import driver_report, summary, table, tyres_report
from .stats import standings, tyre_stats

USAGE = (
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE"
    " | laps driver FILE DRIVER | laps tyres FILE"
)
MIN_LAPS = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output."""
    match argv:
        case ["summary", *args]:
            path, min_laps = file_and_min_laps(args)
            return summary(Path(path).name, standings(load(path), min_laps))
        case ["table", *args]:
            path, min_laps = file_and_min_laps(args)
            return table(standings(load(path), min_laps))
        case ["driver" | "car", path, driver]:
            return driver_report(load(path), driver)
        case ["tyres", path]:
            return tyres_report(tyre_stats(load(path)))
        case _:
            raise LapsError(USAGE)


def file_and_min_laps(args: list[str]) -> tuple[str, int]:
    """Split the arguments after summary or table into FILE and the --min-laps value."""
    match args:
        case [path] if path != "--min-laps":
            return path, 1
        case ["--min-laps", n, path] if MIN_LAPS.fullmatch(n) and int(n) >= 1:
            return path, int(n)
        case _:
            raise LapsError(USAGE)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
