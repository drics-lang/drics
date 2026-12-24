"""Line totals and tax. Pure."""

from __future__ import annotations

from dataclasses import dataclass

from shop.catalog import Product


@dataclass(frozen=True)
class PricedLine:
    sku: str
    name: str
    category: str
    qty: int
    unit: int           # cents per unit
    total: int          # unit * qty


def price_line(p: Product, qty: int) -> PricedLine:
    """The priced line for ``qty`` units of ``p``. Pure. Requires qty > 0 and p.price >= 0."""
    assert qty > 0 and p.price >= 0, "price_line requires qty > 0 and price >= 0"
    return PricedLine(sku=p.sku, name=p.name, category=p.category, qty=qty, unit=p.price,
                      total=p.price * qty)


def subtotal(lines: list[PricedLine]) -> int:
    """The sum of the line totals. Pure."""
    return sum(l.total for l in lines)


def tax(amount: int, bps: int) -> int:
    """Tax on ``amount`` at ``bps`` basis points, rounded half up to a whole cent. Pure.

    Requires amount >= 0 and 0 <= bps <= 10000; the result is from 0 to ``amount``.
    """
    assert amount >= 0 and 0 <= bps <= 10000, "tax requires amount >= 0 and 0 <= bps <= 10000"
    result = (amount * bps + 5000) // 10000
    assert 0 <= result <= amount
    return result
