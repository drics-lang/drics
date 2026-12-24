"""The stock snapshot from data/stock.csv, and reservations. Pure.

Stock is a dict from SKU to units on hand. Functions never change the dict they are given.
"""

from __future__ import annotations

from shop.csvtext import data_lines, fields, parse_int


def parse_stock(text: str) -> dict[str, int]:
    """Parse the stock CSV (sku,qty). Pure; raises ValueError."""
    stock: dict[str, int] = {}
    for n, line in data_lines(text):
        f = fields("stock", n, line, 2)
        qty = parse_int(f[1])
        if qty is None:
            raise ValueError(f"stock line {n}: bad quantity '{f[1]}'")
        if qty < 0:
            raise ValueError(f"stock line {n}: negative quantity")
        stock[f[0]] = qty
    return stock


def reserve(stock: dict[str, int], sku: str, qty: int) -> dict[str, int]:
    """A new stock with ``qty`` units of ``sku`` taken out. Pure.

    A SKU missing from the stock has 0 units. Requires qty > 0. Raises ValueError if there are
    not enough units; ``stock`` itself is never changed.
    """
    assert qty > 0, "reserve requires qty > 0"
    have = stock.get(sku, 0)
    if have < qty:
        raise ValueError(f"not enough {sku}: have {have}, need {qty}")
    out = dict(stock)
    out[sku] = have - qty
    return out


def low_stock(stock: dict[str, int], threshold: int) -> list[tuple[str, int]]:
    """SKUs with fewer than ``threshold`` units, sorted by SKU. Pure."""
    return [(sku, stock[sku]) for sku in sorted(stock) if stock[sku] < threshold]
