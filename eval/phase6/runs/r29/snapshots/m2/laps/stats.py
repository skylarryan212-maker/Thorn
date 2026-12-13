from .model import CarStats, Lap


def standings(laps: list[Lap], min_laps: int = 1) -> list[CarStats]:
    """Each car's results, quickest best lap first, ties broken by car name.

    Cars with fewer than min_laps laps are left out, so the leader is the
    quickest car that remains.
    """
    times: dict[str, list[int]] = {}
    for lap in laps:
        times.setdefault(lap.car, []).append(lap.ms)
    results = [
        CarStats(car, len(ms), min(ms), sum(ms) // len(ms), median(ms))
        for car, ms in times.items()
        if len(ms) >= min_laps
    ]
    return sorted(results, key=lambda r: (r.best_ms, r.car))


def median(ms: list[int]) -> int:
    """The middle lap time; for an even count, the mean of the two middle
    times rounded down to a whole millisecond."""
    ordered = sorted(ms)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) // 2
