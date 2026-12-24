"""Discount codes. Pure."""

from __future__ import annotations

from dataclasses import dataclass

from shop.pricing import PricedLine, subtotal


@dataclass(frozen=True)
class PercentOff:
    percent: int        # percent of the remaining amount, rounded down


@dataclass(frozen=True)
class AmountOff:
    cents: int          # a fixed number of cents


@dataclass(frozen=True)
class BuyXGetY:
    sku: str            # of every x + y units of sku, y are free
    x: int
    y: int


Discount = PercentOff | AmountOff | BuyXGetY


def discount_for(code: str) -> Discount:
    """The discount for a code, case-insensitive. Pure; raises ValueError for an unknown code."""
    table: dict[str, Discount] = {
        "SAVE10": PercentOff(10),
        "SAVE25": PercentOff(25),
        "TENOFF": AmountOff(1000),
        "STICKERS": BuyXGetY("ST-05", 3, 1),
        "CABLES": BuyXGetY("CB-02", 2, 1),
    }
    d = table.get(code.upper())
    if d is None:
        raise ValueError(f"unknown discount code {code}")
    return d


def discount_amount(d: Discount, lines: list[PricedLine], remaining: int) -> int:
    """How much ``d`` takes off, given the order's lines and the amount that remains after the
    discounts before it. Pure.

    Requires remaining >= 0. The result is never negative and never more than ``remaining``.
    """
    assert remaining >= 0, "discount_amount requires remaining >= 0"
    match d:
        case PercentOff(p):
            off = remaining * p // 100
        case AmountOff(a):
            off = a
        case BuyXGetY(sku, x, y):
            off = 0
            for l in lines:
                if l.sku == sku:
                    off += l.qty // (x + y) * y * l.unit
    result = max(0, min(off, remaining))
    assert 0 <= result <= remaining
    return result


def total_discount(lines: list[PricedLine], codes: list[str]) -> int:
    """The total discount of the codes, applied in order, each to what the ones before it left.

    Pure; raises ValueError for an unknown code.
    """
    sub = subtotal(lines)
    remaining = sub
    for code in codes:
        d = discount_for(code)
        remaining -= discount_amount(d, lines, remaining)
    return sub - remaining
