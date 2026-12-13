from dataclasses import dataclass


class LapsError(Exception):
    """A problem with the command line or the input file."""


@dataclass(frozen=True)
class Lap:
    driver: str
    number: int
    ms: int
    tyre: str | None = None  # None in a file without tyres


@dataclass(frozen=True)
class DriverStats:
    driver: str
    laps: int
    best_ms: int
    mean_ms: int
    median_ms: int
    tyres: tuple[str, ...] = ()  # the tyres used, in the order S, M, H


@dataclass(frozen=True)
class TyreStats:
    driver: str
    tyre: str
    laps: int
    best_ms: int
    mean_ms: int
