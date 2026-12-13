from .model import TYRES, DriverStats, Lap, TyreStats


def standings(laps: list[Lap], min_laps: int = 1) -> list[DriverStats]:
    """Each driver's results, quickest best lap first, ties broken by driver name.

    Drivers with fewer than min_laps laps are left out.
    """
    times: dict[str, list[int]] = {}
    used: dict[str, set[str]] = {}
    for lap in laps:
        times.setdefault(lap.driver, []).append(lap.ms)
        if lap.tyre is not None:
            used.setdefault(lap.driver, set()).add(lap.tyre)
    results = [
        DriverStats(
            driver,
            len(ms),
            min(ms),
            sum(ms) // len(ms),
            median(ms),
            tuple(t for t in TYRES if t in used.get(driver, ())),
        )
        for driver, ms in times.items()
        if len(ms) >= min_laps
    ]
    return sorted(results, key=lambda r: (r.best_ms, r.driver))


def tyre_standings(laps: list[Lap]) -> list[TyreStats]:
    """Each driver's results on each tyre, in the order of standings, then S, M, H."""
    rank = {r.driver: i for i, r in enumerate(standings(laps))}
    times: dict[tuple[str, str], list[int]] = {}
    for lap in laps:
        if lap.tyre is not None:
            times.setdefault((lap.driver, lap.tyre), []).append(lap.ms)
    keys = sorted(times, key=lambda key: (rank[key[0]], TYRES.index(key[1])))
    results = []
    for driver, tyre in keys:
        ms = times[(driver, tyre)]
        results.append(TyreStats(driver, tyre, len(ms), min(ms), sum(ms) // len(ms)))
    return results


def median(ms: list[int]) -> int:
    """The middle lap time; for an even count, the mean of the two middle times, rounded down."""
    ordered = sorted(ms)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) // 2
