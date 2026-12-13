from .model import TYRES, CarStats, Lap, TyreStats


def standings(laps: list[Lap], min_laps: int = 1) -> list[CarStats]:
    """Each car's results, quickest best lap first, ties broken by car name."""
    by_car: dict[str, list[Lap]] = {}
    for lap in laps:
        by_car.setdefault(lap.car, []).append(lap)
    results = []
    for car, own in by_car.items():
        if len(own) < min_laps:
            continue
        ms = [lap.ms for lap in own]
        used = tuple(t for t in TYRES if any(lap.tyre == t for lap in own))
        results.append(
            CarStats(car, len(ms), min(ms), sum(ms) // len(ms), median(ms), used)
        )
    return sorted(results, key=lambda r: (r.best_ms, r.car))


def tyre_standings(laps: list[Lap]) -> list[TyreStats]:
    """Each car's results per tyre, cars in standings order, tyres in S, M, H order."""
    results = []
    for car in standings(laps):
        for tyre in car.tyres:
            ms = [lap.ms for lap in laps if lap.car == car.car and lap.tyre == tyre]
            results.append(TyreStats(car.car, tyre, len(ms), min(ms), sum(ms) // len(ms)))
    return results


def median(times: list[int]) -> int:
    ordered = sorted(times)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) // 2
