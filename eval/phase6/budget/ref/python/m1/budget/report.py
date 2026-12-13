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
