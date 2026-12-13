import re

from .model import Lap, LapsError

HEADER = "driver,lap,ms"
HEADER_TYRE = "driver,lap,ms,tyre"
# The headers written before "car" was renamed to "driver" are still accepted.
HEADERS = (HEADER, "car,lap,ms")
HEADERS_TYRE = (HEADER_TYRE, "car,lap,ms,tyre")
TYRES = ("S", "M", "H")
MAX_MS = 86_400_000
DRIVER = re.compile(r"[A-Za-z0-9_-]{1,20}")
NUMBER = re.compile(r"[0-9]{1,9}")


def parse_laps(text: str) -> list[Lap]:
    """Parse and validate the contents of a lap file."""
    lines = text.split("\n")
    if lines[-1] == "":
        lines.pop()
    if not lines or lines[0] not in HEADERS + HEADERS_TYRE:
        raise LapsError(f"line 1: expected {HEADER}")
    header = HEADER_TYRE if lines[0] in HEADERS_TYRE else HEADER
    laps = []
    last_lap: dict[str, int] = {}
    for number, line in enumerate(lines[1:], start=2):
        lap = parse_record(line, number, header)
        if lap.number <= last_lap.get(lap.driver, 0):
            raise LapsError(f"line {number}: lap out of order")
        last_lap[lap.driver] = lap.number
        laps.append(lap)
    return laps


def parse_record(line: str, number: int, header: str = HEADER) -> Lap:
    fields = line.split(",")
    with_tyre = header == HEADER_TYRE
    if len(fields) != (4 if with_tyre else 3):
        raise LapsError(f"line {number}: expected {header}")
    driver, lap_text, ms_text = fields[:3]
    if not DRIVER.fullmatch(driver):
        raise LapsError(f"line {number}: bad driver")
    if not NUMBER.fullmatch(lap_text):
        raise LapsError(f"line {number}: bad lap")
    if not NUMBER.fullmatch(ms_text):
        raise LapsError(f"line {number}: bad time")
    tyre = fields[3] if with_tyre else None
    if with_tyre and tyre not in TYRES:
        raise LapsError(f"line {number}: bad tyre")
    lap, ms = int(lap_text), int(ms_text)
    if lap < 1 or not 1 <= ms <= MAX_MS:
        raise LapsError(f"line {number}: lap or time out of range")
    return Lap(driver, lap, ms, tyre)
