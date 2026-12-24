"""Returns of earlier orders. Pure functions only.

returns.csv is ``ref,customer,sku,qty,reason``. A return is accepted when the customer and the
product exist and the reason is one of ``damaged``, ``unwanted`` or ``late``. An accepted return
puts the units back in stock and refunds the customer's tier unit price (no bulk reduction) for
each unit; ``damaged`` returns are not restocked. A refund is never taxed.
"""

from __future__ import annotations

from dataclasses import dataclass

from shop import catalog, pricing, text
from shop.model import DataError, StockItem

REASONS = ("damaged", "unwanted", "late")


@dataclass(frozen=True)
class Return:
    ref: str
    customer: str
    sku: str
    qty: int
    reason: str


@dataclass(frozen=True)
class Refund:
    ref: str
    customer: str
    sku: str
    qty: int
    amount: int
    restock: bool


def parse_returns(src: str) -> list:
    """returns.csv as a list of Returns, in file order."""
    out = []
    for line in text.data_lines(src):
        ref, cid, sku, qty, reason = text.fields(line, 5, "returns")
        n = text.nat(qty, f"return {ref} qty")
        if n == 0:
            raise DataError(f"return {ref}: qty must be at least 1")
        out.append(Return(ref, cid, sku, n, reason))
    return out


def check(ctx, ret: Return):
    """Why a return cannot be accepted, or None."""
    if catalog.find_customer(ctx.customers, ret.customer) is None:
        return f"unknown customer {ret.customer}"
    if catalog.find_product(ctx.catalog, ret.sku) is None:
        return f"unknown product {ret.sku}"
    if ret.reason not in REASONS:
        return f"unknown reason {ret.reason}"
    return None


def refund(ctx, ret: Return) -> Refund:
    """The refund of an accepted return."""
    cust = ctx.customers[ret.customer]
    unit = pricing.unit_price(ctx.catalog[ret.sku], cust.tier, 1)
    return Refund(ret.ref, ret.customer, ret.sku, ret.qty, unit * ret.qty, ret.reason != "damaged")


def restock(stock: dict, rf: Refund) -> dict:
    """The stock after a refund's units are put back (unchanged for a damaged return)."""
    if not rf.restock:
        return stock
    out = dict(stock)
    item = out.get(rf.sku)
    if item is None:
        out[rf.sku] = StockItem(rf.sku, rf.qty, 0)
    else:
        out[rf.sku] = StockItem(rf.sku, item.units + rf.qty, item.reorder_at)
    return out


def refund_event(rf: Refund) -> str:
    """The audit line of a refund."""
    return f"REFUND {rf.ref} {rf.customer} {rf.sku} {rf.qty} {rf.amount}"


def refused_event(ret: Return, why: str) -> str:
    """The audit line of a refused return."""
    return f"NORETURN {ret.ref} {why}"
