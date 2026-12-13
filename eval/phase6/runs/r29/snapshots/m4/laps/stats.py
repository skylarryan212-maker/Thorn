from .model import DriverStats, Lap, TyreStats

TYRES = ("S", "M", "H")


def standings(laps: list[Lap], min_laps: int = 1) -> list[DriverStats]:
    """Each driver's results, quickest best lap first, ties broken by driver name.

    Drivers with fewer than min_laps laps are left out, so the leader is the
    quickest driver that remains.
    """
    results = []
    for driver, own in group_by_driver(laps).items():
        ms = [lap.ms for lap in own]
        if len(ms) >= min_laps:
            results.append(
                DriverStats(
                    driver,
                    len(ms),
                    min(ms),
                    sum(ms) // len(ms),
                    median(ms),
                    tyres_used(own),
                )
            )
    return sorted(results, key=lambda r: (r.best_ms, r.driver))


def tyre_stats(laps: list[Lap]) -> list[TyreStats]:
    """Each driver's best and mean lap on each tyre they used. Drivers are in
    the same order as standings(), and each driver's tyres in the order S, M, H."""
    by_driver = group_by_driver(laps)
    rows = []
    for result in standings(laps):
        own = by_driver[result.driver]
        for tyre in result.tyres:
            ms = [lap.ms for lap in own if lap.tyre == tyre]
            rows.append(
                TyreStats(result.driver, tyre, len(ms), min(ms), sum(ms) // len(ms))
            )
    return rows


def group_by_driver(laps: list[Lap]) -> dict[str, list[Lap]]:
    """Each driver's laps, in the order the drivers first appear."""
    by_driver: dict[str, list[Lap]] = {}
    for lap in laps:
        by_driver.setdefault(lap.driver, []).append(lap)
    return by_driver


def tyres_used(own: list[Lap]) -> tuple[str, ...]:
    """The tyres a driver used, in the order S, M, H."""
    used = {lap.tyre for lap in own}
    return tuple(tyre for tyre in TYRES if tyre in used)


def median(ms: list[int]) -> int:
    """The middle lap time; for an even count, the mean of the two middle
    times rounded down to a whole millisecond."""
    ordered = sorted(ms)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) // 2
