from dataclasses import dataclass

# Tyre compounds in the order they are listed: soft, medium, hard.
TYRES = ("S", "M", "H")


class LapsError(Exception):
    """A problem with the command line or the input file."""


@dataclass(frozen=True)
class Lap:
    driver: str
    number: int
    ms: int
    tyre: str | None = None  # None in a file without tyre information


@dataclass(frozen=True)
class DriverStats:
    driver: str
    laps: int
    best_ms: int
    mean_ms: int
    median_ms: int
    tyres: tuple[str, ...] = ()  # the tyres the driver used, in TYRES order


@dataclass(frozen=True)
class TyreStats:
    driver: str
    tyre: str
    laps: int
    best_ms: int
    mean_ms: int
