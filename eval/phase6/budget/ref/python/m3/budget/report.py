from .model import Entry, money


def summary(entries: list[Entry]) -> str:
    income = sum(e.cents for e in entries if e.cents > 0)
    spending = -sum(e.cents for e in entries if e.cents < 0)
    return "\n".join([
        f"entries {len(entries)}",
        f"income {money(income)}",
        f"spending {money(spending)}",
        f"balance {money(income - spending)}",
    ])


def month(entries: list[Entry], which: str) -> str:
    totals: dict[str, int] = {}
    for e in entries:
        if e.date[:7] == which:
            totals[e.category] = totals.get(e.category, 0) + e.cents
    rows = sorted(totals.items(), key=lambda kv: (kv[1], kv[0]))
    lines = [f"{name:<20} {money(total):>10}" for name, total in rows]
    lines.append(f"{'TOTAL':<20} {money(sum(totals.values())):>10}")
    return "\n".join(lines)


def check(entries: list[Entry], limits: dict[str, int], which: str) -> str:
    spent: dict[str, int] = {}
    for e in entries:
        if e.date[:7] == which and e.cents < 0:
            spent[e.category] = spent.get(e.category, 0) - e.cents
    over = [(spent.get(c, 0) - limit, c, limit) for c, limit in limits.items() if spent.get(c, 0) > limit]
    if not over:
        return "within limits"
    over.sort(key=lambda t: (-t[0], t[1]))
    return "\n".join(
        f"{c} over by {money(excess)} (spent {money(excess + limit)} of {money(limit)})"
        for excess, c, limit in over
    )
