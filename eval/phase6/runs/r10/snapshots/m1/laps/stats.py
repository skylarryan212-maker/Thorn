from .model import CarStats, Lap


def median(times: list[int]) -> int:
    """Median of a non-empty list; an even count gives the mean of the middle two, rounded down."""
    ordered = sorted(times)
    mid = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[mid]
    return (ordered[mid - 1] + ordered[mid]) // 2


def standings(laps: list[Lap], min_laps: int = 1) -> list[CarStats]:
    """Each car's results, quickest best lap first, ties broken by car name.

    Cars with fewer than min_laps laps are left out.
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
