import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import driver_report, summary, table, tyre_report
from .stats import standings, tyre_stats

USAGE = (
    "usage: laps summary [--min-laps N] FILE "
    "| laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE"
)
COUNT = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output. `car` is an alias of `driver`."""
    match argv:
        case ["summary", *rest]:
            path, min_laps = file_and_min_laps(rest)
            return summary(Path(path).name, standings(load(path), min_laps))
        case ["table", *rest]:
            path, min_laps = file_and_min_laps(rest)
            return table(standings(load(path), min_laps))
        case ["driver" | "car", path, driver]:
            return driver_report(load(path), driver)
        case ["tyres", path]:
            return tyre_report(tyre_stats(load(path)))
        case _:
            raise LapsError(USAGE)


def file_and_min_laps(args: list[str]) -> tuple[str, int]:
    """Split the arguments after summary or table into FILE and the minimum
    number of laps: 1 unless `--min-laps N` comes before the file."""
    match args:
        case ["--min-laps", count, path] if COUNT.fullmatch(count) and int(count) >= 1:
            return path, int(count)
        case [path] if path != "--min-laps":
            return path, 1
    raise LapsError(USAGE)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
