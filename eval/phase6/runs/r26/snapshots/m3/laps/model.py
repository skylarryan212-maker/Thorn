from dataclasses import dataclass

# Tyre compounds in the order they are listed: soft, medium, hard.
TYRES = ("S", "M", "H")


class LapsError(Exception):
    """A problem with the command line or the input file."""


@dataclass(frozen=True)
class Lap:
    car: str
    number: int
    ms: int
    tyre: str | None = None  # None in a file without tyre information


@dataclass(frozen=True)
class CarStats:
    car: str
    laps: int
    best_ms: int
    mean_ms: int
    median_ms: int
    tyres: tuple[str, ...] = ()  # the tyres the car used, in TYRES order


@dataclass(frozen=True)
class TyreStats:
    car: str
    tyre: str
    laps: int
    best_ms: int
    mean_ms: int
