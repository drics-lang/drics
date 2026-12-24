from dataclasses import dataclass


@dataclass
class Sale:
    region: str
    month: int
    amount: int


@dataclass
class PivotRow:
    region: str
    cells: list[int]
    total: int


def pivot(sales: list[Sale], months: int) -> list[PivotRow]:
    if months < 1:
        raise ValueError("no months")
    for i, s in enumerate(sales, 1):
        if s.month < 1 or s.month > months:
            raise ValueError(f"sale {i}: bad month")
        if s.amount < 0:
            raise ValueError(f"sale {i}: negative amount")
    by: dict[str, list[int]] = {}
    alls = [0] * months
    for s in sales:
        by.setdefault(s.region, [0] * months)[s.month - 1] += s.amount
        alls[s.month - 1] += s.amount
    rows = [PivotRow(r, c, sum(c)) for r, c in by.items()]
    rows.sort(key=lambda r: (-r.total, r.region))
    rows.append(PivotRow("*", alls, sum(alls)))
    return rows
