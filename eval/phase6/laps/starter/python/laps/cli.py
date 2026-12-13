from pathlib import Path

from .model import Lap, LapsError
from .parse import parse_laps
from .report import car_report, summary, table
from .stats import standings

USAGE = "usage: laps summary FILE | laps table FILE | laps car FILE CAR"


def run(argv: list[str]) -> str:
    """Run one command and return its output."""
    match argv:
        case ["summary", path]:
            return summary(Path(path).name, standings(load(path)))
        case ["table", path]:
            return table(standings(load(path)))
        case ["car", path, car]:
            return car_report(load(path), car)
        case _:
            raise LapsError(USAGE)


def load(path: str) -> list[Lap]:
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        raise LapsError(f"cannot read {path}") from None
    return parse_laps(text)
