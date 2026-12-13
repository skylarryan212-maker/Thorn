from .model import TYRES, CarStats, Lap, TyreStats


def standings(laps: list[Lap], min_laps: int = 1) -> list[CarStats]:
    """Each car's results, quickest best lap first, ties broken by car name.

    Cars with fewer than min_laps laps are left out.
    """
    times: dict[str, list[int]] = {}
    used: dict[str, set[str]] = {}
    for lap in laps:
        times.setdefault(lap.car, []).append(lap.ms)
        if lap.tyre is not None:
            used.setdefault(lap.car, set()).add(lap.tyre)
    results = [
        CarStats(
            car,
            len(ms),
            min(ms),
            sum(ms) // len(ms),
            median(ms),
            tuple(t for t in TYRES if t in used.get(car, ())),
        )
        for car, ms in times.items()
        if len(ms) >= min_laps
    ]
    return sorted(results, key=lambda r: (r.best_ms, r.car))


def tyre_standings(laps: list[Lap]) -> list[TyreStats]:
    """Each car's results on each tyre, in the order of standings, then S, M, H."""
    rank = {r.car: i for i, r in enumerate(standings(laps))}
    times: dict[tuple[str, str], list[int]] = {}
    for lap in laps:
        if lap.tyre is not None:
            times.setdefault((lap.car, lap.tyre), []).append(lap.ms)
    keys = sorted(times, key=lambda key: (rank[key[0]], TYRES.index(key[1])))
    results = []
    for car, tyre in keys:
        ms = times[(car, tyre)]
        results.append(TyreStats(car, tyre, len(ms), min(ms), sum(ms) // len(ms)))
    return results


def median(ms: list[int]) -> int:
    """The middle lap time; for an even count, the mean of the two middle times, rounded down."""
    ordered = sorted(ms)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) // 2
