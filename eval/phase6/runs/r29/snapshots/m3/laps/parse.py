import re

from .model import Lap, LapsError

HEADER = "car,lap,ms"
HEADER_TYRES = "car,lap,ms,tyre"
TYRES = ("S", "M", "H")
MAX_MS = 86_400_000
CAR = re.compile(r"[A-Za-z0-9_-]{1,20}")
NUMBER = re.compile(r"[0-9]{1,9}")


def parse_laps(text: str) -> list[Lap]:
    """Parse and validate the contents of a lap file."""
    lines = text.split("\n")
    if lines[-1] == "":
        lines.pop()
    if not lines or lines[0] not in (HEADER, HEADER_TYRES):
        raise LapsError(f"line 1: expected {HEADER}")
    has_tyres = lines[0] == HEADER_TYRES
    laps = []
    last_lap: dict[str, int] = {}
    for number, line in enumerate(lines[1:], start=2):
        lap = parse_record(line, number, has_tyres)
        if lap.number <= last_lap.get(lap.car, 0):
            raise LapsError(f"line {number}: lap out of order")
        last_lap[lap.car] = lap.number
        laps.append(lap)
    return laps


def parse_record(line: str, number: int, has_tyres: bool) -> Lap:
    fields = line.split(",")
    if len(fields) != (4 if has_tyres else 3):
        expected = HEADER_TYRES if has_tyres else HEADER
        raise LapsError(f"line {number}: expected {expected}")
    car, lap_text, ms_text = fields[:3]
    if not CAR.fullmatch(car):
        raise LapsError(f"line {number}: bad car")
    if not NUMBER.fullmatch(lap_text):
        raise LapsError(f"line {number}: bad lap")
    if not NUMBER.fullmatch(ms_text):
        raise LapsError(f"line {number}: bad time")
    lap, ms = int(lap_text), int(ms_text)
    if lap < 1 or not 1 <= ms <= MAX_MS:
        raise LapsError(f"line {number}: lap or time out of range")
    tyre = None
    if has_tyres:
        tyre = fields[3]
        if tyre not in TYRES:
            raise LapsError(f"line {number}: bad tyre")
    return Lap(car, lap, ms, tyre)
