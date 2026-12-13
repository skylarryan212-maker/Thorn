from .model import CarStats, Lap, TyreStats

TYRES = ("S", "M", "H")


def standings(laps: list[Lap], min_laps: int = 1) -> list[CarStats]:
    """Each car's results, quickest best lap first, ties broken by car name.

    Cars with fewer than min_laps laps are left out, so the leader is the
    quickest car that remains.
    """
    results = []
    for car, own in group_by_car(laps).items():
        ms = [lap.ms for lap in own]
        if len(ms) >= min_laps:
            results.append(
                CarStats(
                    car,
                    len(ms),
                    min(ms),
                    sum(ms) // len(ms),
                    median(ms),
                    tyres_used(own),
                )
            )
    return sorted(results, key=lambda r: (r.best_ms, r.car))


def tyre_stats(laps: list[Lap]) -> list[TyreStats]:
    """Each car's best and mean lap on each tyre it used. Cars are in the
    same order as standings(), and each car's tyres in the order S, M, H."""
    by_car = group_by_car(laps)
    rows = []
    for result in standings(laps):
        own = by_car[result.car]
        for tyre in result.tyres:
            ms = [lap.ms for lap in own if lap.tyre == tyre]
            rows.append(TyreStats(result.car, tyre, len(ms), min(ms), sum(ms) // len(ms)))
    return rows


def group_by_car(laps: list[Lap]) -> dict[str, list[Lap]]:
    """Each car's laps, in the order the cars first appear."""
    by_car: dict[str, list[Lap]] = {}
    for lap in laps:
        by_car.setdefault(lap.car, []).append(lap)
    return by_car


def tyres_used(own: list[Lap]) -> tuple[str, ...]:
    """The tyres a car used, in the order S, M, H."""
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
