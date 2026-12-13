from .model import TYRES, DriverStats, Lap, TyreStats


def standings(laps: list[Lap], min_laps: int = 1) -> list[DriverStats]:
    """Each driver's results, quickest best lap first, ties broken by driver name."""
    by_driver: dict[str, list[Lap]] = {}
    for lap in laps:
        by_driver.setdefault(lap.driver, []).append(lap)
    results = []
    for driver, own in by_driver.items():
        if len(own) < min_laps:
            continue
        ms = [lap.ms for lap in own]
        used = tuple(t for t in TYRES if any(lap.tyre == t for lap in own))
        results.append(
            DriverStats(driver, len(ms), min(ms), sum(ms) // len(ms), median(ms), used)
        )
    return sorted(results, key=lambda r: (r.best_ms, r.driver))


def tyre_standings(laps: list[Lap]) -> list[TyreStats]:
    """Each driver's results per tyre, drivers in standings order, tyres in S, M, H order."""
    results = []
    for driver in standings(laps):
        for tyre in driver.tyres:
            ms = [lap.ms for lap in laps if lap.driver == driver.driver and lap.tyre == tyre]
            results.append(TyreStats(driver.driver, tyre, len(ms), min(ms), sum(ms) // len(ms)))
    return results


def median(times: list[int]) -> int:
    ordered = sorted(times)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) // 2
