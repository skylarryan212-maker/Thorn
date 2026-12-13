import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import driver_report, summary, table, tyre_table
from .stats import standings, tyre_stats

USAGE = (
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE"
    " | laps driver FILE DRIVER | laps tyres FILE"
)
MIN_LAPS_VALUE = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output; an empty string means no output."""
    match argv:
        case ["summary" | "table" as command, *rest]:
            min_laps, path = split_min_laps(rest)
            results = standings(load(path), min_laps)
            if command == "summary":
                return summary(Path(path).name, results)
            return table(results)
        case ["driver" | "car", path, driver]:
            return driver_report(load(path), driver)
        case ["tyres", path] if path != "--min-laps":
            return tyre_table(tyre_stats(load(path)))
        case _:
            raise LapsError(USAGE)


def split_min_laps(args: list[str]) -> tuple[int, str]:
    """Split the arguments `[--min-laps N] FILE` into the minimum N (default 1) and FILE."""
    match args:
        case [path] if path != "--min-laps":
            return 1, path
        case ["--min-laps", count, path] if MIN_LAPS_VALUE.fullmatch(count):
            if int(count) >= 1:
                return int(count), path
    raise LapsError(USAGE)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
