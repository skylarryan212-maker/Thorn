from .model import CATEGORY, AMOUNT, BudgetError


def parse_limits(text: str, name: str) -> dict[str, int]:
    """Parse and validate a limits file: category to limit in cents."""
    limits: dict[str, int] = {}
    for number, line in enumerate(text.split("\n"), start=1):
        fields = line.split()
        if not fields or fields[0].startswith("#"):
            continue
        if len(fields) != 2:
            raise BudgetError(f"{name} line {number}: expected CATEGORY AMOUNT")
        category, amount = fields
        if not CATEGORY.fullmatch(category):
            raise BudgetError(f"{name} line {number}: bad category")
        m = AMOUNT.fullmatch(amount)
        cents = int(m.group(2)) * 100 + int(m.group(3)) if m and not m.group(1) else 0
        if cents == 0:
            raise BudgetError(f"{name} line {number}: bad amount")
        if category in limits:
            raise BudgetError(f"{name} line {number}: duplicate category")
        limits[category] = cents
    return limits
