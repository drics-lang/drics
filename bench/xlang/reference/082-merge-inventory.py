from dataclasses import dataclass


@dataclass
class Stock:
    sku: str
    qty: int


def merge_inventory(a: list[Stock], b: list[Stock]) -> list[Stock]:
    totals: dict[str, int] = {}
    for s in a + b:
        totals[s.sku] = totals.get(s.sku, 0) + s.qty
    for sku in sorted(totals):
        if totals[sku] < 0:
            raise ValueError(f"negative stock for {sku}")
    return [Stock(sku, totals[sku]) for sku in sorted(totals) if totals[sku] != 0]
