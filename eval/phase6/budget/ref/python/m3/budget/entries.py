from .model import CATEGORY, BudgetError, Entry, parse_cents, valid_date


def parse_entries(text: str, name: str) -> list[Entry]:
    """Parse and validate a budget file."""
    entries = []
    previous = ""
    for number, line in enumerate(text.split("\n"), start=1):
        fields = line.split()
        if not fields or fields[0].startswith("#"):
            continue
        if len(fields) < 3:
            raise BudgetError(f"{name} line {number}: expected DATE AMOUNT CATEGORY")
        date, amount, category = fields[:3]
        if not valid_date(date):
            raise BudgetError(f"{name} line {number}: bad date")
        cents = parse_cents(amount)
        if cents is None or cents == 0:
            raise BudgetError(f"{name} line {number}: bad amount")
        if not CATEGORY.fullmatch(category):
            raise BudgetError(f"{name} line {number}: bad category")
        if date < previous:
            raise BudgetError(f"{name} line {number}: out of date order")
        previous = date
        entries.append(Entry(date, cents, category))
    return entries
