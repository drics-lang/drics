"""The daily report, as text. Pure."""

from __future__ import annotations

from shop.checkout import Batch
from shop.inventory import low_stock


def money(cents: int) -> str:
    """Cents as dollars: 1205 -> "$12.05". Pure. Requires cents >= 0."""
    assert cents >= 0, "money requires cents >= 0"
    return f"${cents // 100}.{cents % 100:02d}"


def units_sold(b: Batch) -> list[tuple[str, int]]:
    """Units sold per SKU over the accepted orders, most first, then by SKU. Pure."""
    m: dict[str, int] = {}
    for r in b.receipts:
        for l in r.lines:
            m[l.sku] = m.get(l.sku, 0) + l.qty
    return sorted(m.items(), key=lambda p: (-p[1], p[0]))


def render_report(b: Batch, low_threshold: int) -> str:
    """The daily report. Pure."""
    revenue = sum(r.total for r in b.receipts)
    taxes = sum(r.tax for r in b.receipts)
    discounts = sum(r.discount for r in b.receipts)
    out = "Daily report\n"
    out += f"Orders: {len(b.receipts)} accepted, {len(b.rejected)} rejected\n"
    out += f"Revenue: {money(revenue)} (tax {money(taxes)}, discounts {money(discounts)})\n"
    out += "Units sold:\n"
    for sku, n in units_sold(b):
        out += f"  {sku}: {n}\n"
    if b.rejected:
        out += "Rejected:\n"
        for order_id, why in b.rejected:
            out += f"  {order_id}: {why}\n"
    low = low_stock(b.stock, low_threshold)
    if low:
        out += "Low stock:\n"
        for sku, n in low:
            out += f"  {sku}: {n}\n"
    return out
