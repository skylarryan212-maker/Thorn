from dataclasses import dataclass


class LapsError(Exception):
    """A problem with the command line or the input file."""


@dataclass(frozen=True)
class Lap:
    car: str
    number: int
    ms: int


@dataclass(frozen=True)
class CarStats:
    car: str
    laps: int
    best_ms: int
    mean_ms: int
    median_ms: int
