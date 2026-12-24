"""Placing one order, and the whole batch. Pure."""

from __future__ import annotations

from dataclasses import dataclass, field

from shop.catalog import Product, find_product
from shop.discounts import total_discount
from shop.inventory import reserve
from shop.orders import Order
from shop.pricing import PricedLine, price_line, subtotal, tax


@dataclass
class Receipt:
    order_id: str
    customer: str
    lines: list[PricedLine]
    subtotal: int
    discount: int
    tax: int
    total: int          # subtotal - discount + tax


@dataclass
class Batch:
    receipts: list[Receipt] = field(default_factory=list)          # accepted, in file order
    rejected: list[tuple[str, str]] = field(default_factory=list)  # (order id, reason), in file order
    stock: dict[str, int] = field(default_factory=dict)            # stock after the accepted orders


def place_order(catalog: list[Product], stock: dict[str, int], order: Order,
                tax_bps: int) -> tuple[Receipt, dict[str, int]]:
    """Price one order and take its units out of the stock. Pure.

    Returns the receipt and the new stock. An order is all or nothing: raises ValueError with the
    reason, and ``stock`` is never changed.
    """
    if not order.lines:
        raise ValueError("no items")
    left = stock
    lines: list[PricedLine] = []
    for item in order.lines:
        if item.qty <= 0:
            raise ValueError(f"bad quantity {item.qty} for {item.sku}")
        p = find_product(catalog, item.sku)
        if p is None:
            raise ValueError(f"unknown SKU {item.sku}")
        left = reserve(left, item.sku, item.qty)
        lines.append(price_line(p, item.qty))
    sub = subtotal(lines)
    off = total_discount(lines, order.codes)
    t = tax(sub - off, tax_bps)
    r = Receipt(order_id=order.id, customer=order.customer, lines=lines, subtotal=sub,
                discount=off, tax=t, total=sub - off + t)
    return r, left


def process_orders(catalog: list[Product], stock: dict[str, int], orders: list[Order],
                   tax_bps: int) -> Batch:
    """Place every order in turn; rejected orders leave the stock unchanged. Pure."""
    b = Batch(stock=dict(stock))
    for o in orders:
        try:
            r, left = place_order(catalog, b.stock, o, tax_bps)
        except ValueError as e:
            b.rejected.append((o.id, str(e)))
            continue
        b.receipts.append(r)
        b.stock = left
    return b
