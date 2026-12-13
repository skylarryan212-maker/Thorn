import re
from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import car_report, summary, table, tyres_report
from .stats import standings, tyre_standings

USAGE = (
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE"
    " | laps car FILE CAR | laps tyres FILE"
)
MIN_LAPS = re.compile(r"[0-9]{1,9}")


def run(argv: list[str]) -> str:
    """Run one command and return its output."""
    match argv:
        case ["summary", *rest]:
            min_laps, path = parse_options(rest)
            return summary(Path(path).name, standings(load(path), min_laps))
        case ["table", *rest]:
            min_laps, path = parse_options(rest)
            return table(standings(load(path), min_laps))
        case ["car", path, car]:
            return car_report(load(path), car)
        case ["tyres", path]:
            return tyres_report(tyre_standings(load(path)))
        case _:
            raise LapsError(USAGE)


def parse_options(args: list[str]) -> tuple[int, str]:
    """Split the arguments after summary/table into the minimum laps and the file."""
    match args:
        case [path]:
            return 1, path
        case ["--min-laps", count, path] if MIN_LAPS.fullmatch(count) and int(count) >= 1:
            return int(count), path
        case _:
            raise LapsError(USAGE)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
