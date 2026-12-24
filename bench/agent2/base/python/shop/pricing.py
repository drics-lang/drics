"""Tier prices, bulk breaks and priced lines. Pure functions only.

The unit price of a line is the list price, less the customer's tier reduction (gold 10%,
silver 5%), less the bulk reduction (3%) when the line has at least ``bulk_min()`` units. Each
reduction is rounded half up to the cent and taken from what the one before it left.
"""

from shop import money
from shop.model import PricedLine, Product, Rejected


def tier_pct(tier: str) -> int:
    """The tier reduction in percent."""
    return {"gold": 10, "silver": 5}.get(tier, 0)


def bulk_min() -> int:
    """The quantity from which a line gets the bulk reduction."""
    return 10


def bulk_pct() -> int:
    """The bulk reduction in percent."""
    return 3


def unit_price(product: Product, tier: str, qty: int) -> int:
    """The price of one unit for this tier and quantity."""
    p = product.price
    p -= money.pct_of(p, tier_pct(tier))
    if qty >= bulk_min():
        p -= money.pct_of(p, bulk_pct())
    return p


def price_line(product: Product, qty: int, tier: str) -> PricedLine:
    """One priced line."""
    unit = unit_price(product, tier, qty)
    return PricedLine(product.sku, product.name, product.category, qty, unit, unit * qty,
                      product.tax_class, product.weight_g * qty)


def price_lines(catalog: dict, lines, tier: str) -> tuple:
    """Every line priced. Raises Rejected("unknown product SKU") for a sku not in the catalog."""
    out = []
    for ln in lines:
        p = catalog.get(ln.sku)
        if p is None:
            raise Rejected(f"unknown product {ln.sku}")
        out.append(price_line(p, ln.qty, tier))
    return tuple(out)


def subtotal(lines) -> int:
    """The sum of the lines' gross amounts."""
    return sum(ln.gross for ln in lines)


def total_weight(lines) -> int:
    """The weight of all lines, grams."""
    return sum(ln.weight_g for ln in lines)


def units(lines) -> int:
    """Units in the priced lines."""
    return sum(ln.qty for ln in lines)
