import json

from .model import CarStats, Lap, LapsError, TyreStats
from .timefmt import clock, gap


def summary(file_name: str, results: list[CarStats]) -> str:
    rows = [
        {
            "car": r.car,
            "laps": r.laps,
            "best_ms": r.best_ms,
            "mean_ms": r.mean_ms,
            "median_ms": r.median_ms,
            "tyres": list(r.tyres),
        }
        for r in results
    ]
    return json.dumps({"file": file_name, "results": rows}, separators=(",", ":"))


def table(results: list[CarStats]) -> str:
    header = f"{'POS':>3} {'CAR':<12} {'LAPS':>4} {'BEST':>8} {'MEAN':>8} {'MEDIAN':>8} {'GAP':>8}"
    lines = [header]
    leader = results[0].best_ms if results else 0
    for pos, r in enumerate(results, start=1):
        delta = "-" if pos == 1 else gap(r.best_ms - leader)
        lines.append(
            f"{pos:>3} {r.car:<12} {r.laps:>4} {clock(r.best_ms):>8} "
            f"{clock(r.mean_ms):>8} {clock(r.median_ms):>8} {delta:>8}"
        )
    return "\n".join(lines)


def car_report(laps: list[Lap], car: str) -> str:
    own = [lap for lap in laps if lap.car == car]
    if not own:
        raise LapsError(f"no such car: {car}")
    best = min(range(len(own)), key=lambda i: own[i].ms)
    best_ms = own[best].ms
    lines = [f"{car}: {len(own)} laps, best {clock(best_ms)} on lap {own[best].number}"]
    for i, lap in enumerate(own):
        delta = "best" if i == best else gap(lap.ms - best_ms)
        line = f"{lap.number:>3} {clock(lap.ms)} {delta}"
        if lap.tyre is not None:
            line += f" {lap.tyre}"
        lines.append(line)
    return "\n".join(lines)


def tyres_report(results: list[TyreStats]) -> str:
    """One line per car and tyre; prints nothing when there are no tyres."""
    return "\n".join(
        f"{r.car} {r.tyre} {r.laps} {clock(r.best_ms)} {clock(r.mean_ms)}" for r in results
    )
