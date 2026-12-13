from .model import DriverStats, Lap, TyreStats

TYRE_ORDER = ("S", "M", "H")


def median(times: list[int]) -> int:
    """The median time; for an even count, the mean of the middle two rounded down."""
    ordered = sorted(times)
    mid = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[mid]
    return (ordered[mid - 1] + ordered[mid]) // 2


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
            tuple(t for t in TYRE_ORDER if t in used.get(driver, ())),
        )
        for driver, ms in times.items()
        if len(ms) >= min_laps
    ]
    return sorted(results, key=lambda r: (r.best_ms, r.driver))


def tyre_stats(laps: list[Lap]) -> list[TyreStats]:
    """Each driver's results on each tyre it used: drivers in standings order, tyres S, M, H."""
    times: dict[tuple[str, str], list[int]] = {}
    for lap in laps:
        if lap.tyre is not None:
            times.setdefault((lap.driver, lap.tyre), []).append(lap.ms)
    results = []
    for driver in standings(laps):
        for tyre in TYRE_ORDER:
            ms = times.get((driver.driver, tyre))
            if ms:
                results.append(TyreStats(driver.driver, tyre, len(ms), min(ms), sum(ms) // len(ms)))
    return results
