from .model import CarStats, Lap


def standings(laps: list[Lap]) -> list[CarStats]:
    """Each car's results, quickest best lap first, ties broken by car name."""
    times: dict[str, list[int]] = {}
    for lap in laps:
        times.setdefault(lap.car, []).append(lap.ms)
    results = [
        CarStats(car, len(ms), min(ms), sum(ms) // len(ms)) for car, ms in times.items()
    ]
    return sorted(results, key=lambda r: (r.best_ms, r.car))
