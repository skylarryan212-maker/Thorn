import json

from .model import DriverStats, Lap, LapsError, TyreStats
from .timefmt import clock, gap


def summary(file_name: str, results: list[DriverStats]) -> str:
    rows = [
        {
            "driver": r.driver,
            "laps": r.laps,
            "best_ms": r.best_ms,
            "mean_ms": r.mean_ms,
            "median_ms": r.median_ms,
            "tyres": list(r.tyres),
        }
        for r in results
    ]
    return json.dumps({"file": file_name, "results": rows}, separators=(",", ":"))


def table(results: list[DriverStats]) -> str:
    header = (
        f"{'POS':>3} {'DRIVER':<12} {'LAPS':>4} {'BEST':>8} {'MEAN':>8} "
        f"{'MEDIAN':>8} {'GAP':>8}"
    )
    lines = [header]
    leader = results[0].best_ms if results else 0
    for pos, r in enumerate(results, start=1):
        delta = "-" if pos == 1 else gap(r.best_ms - leader)
        lines.append(
            f"{pos:>3} {r.driver:<12} {r.laps:>4} {clock(r.best_ms):>8} "
            f"{clock(r.mean_ms):>8} {clock(r.median_ms):>8} {delta:>8}"
        )
    return "\n".join(lines)


def driver_report(laps: list[Lap], driver: str) -> str:
    own = [lap for lap in laps if lap.driver == driver]
    if not own:
        raise LapsError(f"no such driver: {driver}")
    best = min(range(len(own)), key=lambda i: own[i].ms)
    best_ms = own[best].ms
    lines = [
        f"{driver}: {len(own)} laps, best {clock(best_ms)} on lap {own[best].number}"
    ]
    for i, lap in enumerate(own):
        delta = "best" if i == best else gap(lap.ms - best_ms)
        tyre = "" if lap.tyre is None else f" {lap.tyre}"
        lines.append(f"{lap.number:>3} {clock(lap.ms)} {delta}{tyre}")
    return "\n".join(lines)


def tyre_report(rows: list[TyreStats]) -> str:
    """One line per driver and tyre; empty for a file without tyres."""
    return "\n".join(
        f"{r.driver} {r.tyre} {r.laps} {clock(r.best_ms)} {clock(r.mean_ms)}"
        for r in rows
    )
