"""Discount codes. Pure functions only.

Codes are case-insensitive and an order may list several, separated by ``;``. They are applied
in the order written, each to what the codes before it left; a code written twice counts once.
An unknown code rejects the order when the context is strict, and is ignored otherwise.

    SAVE10    10% off
    SAVE25    25% off
    TENOFF    10.00 off
    CABLES    USB cables (CB-02): buy 2, get 1 free, per line
    HW15      15% off the hardware lines
    SHIPFREE  free standard shipping (takes nothing off the goods)
"""

from __future__ import annotations

from dataclasses import dataclass

from shop import money, pricing
from shop.model import Order, Rejected


@dataclass(frozen=True)
class Percent:
    pct: int


@dataclass(frozen=True)
class Fixed:
    cents: int


@dataclass(frozen=True)
class BuyGet:
    sku: str
    buy: int
    free: int


@dataclass(frozen=True)
class CategoryOff:
    category: str
    pct: int


@dataclass(frozen=True)
class FreeShipping:
    pass


CODES = {
    "SAVE10": Percent(10),
    "SAVE25": Percent(25),
    "TENOFF": Fixed(1000),
    "CABLES": BuyGet("CB-02", 2, 1),
    "HW15": CategoryOff("hardware", 15),
    "SHIPFREE": FreeShipping(),
}


def lookup(code: str):
    """The discount of a code (any case), or None for an unknown code."""
    return CODES.get(code.strip().upper())


def normalize(codes) -> list:
    """The codes in upper case, each once, in the order first written."""
    out = []
    for c in codes:
        u = c.strip().upper()
        if u != "" and u not in out:
            out.append(u)
    return out


def amount(d, lines, remaining: int) -> int:
    """What discount ``d`` takes off lines whose discounted subtotal so far is ``remaining``."""
    if isinstance(d, Percent):
        off = money.pct_of(remaining, d.pct)
    elif isinstance(d, Fixed):
        off = d.cents
    elif isinstance(d, BuyGet):
        off = 0
        for ln in lines:
            if ln.sku == d.sku:
                off += (ln.qty // (d.buy + d.free)) * d.free * ln.unit
    elif isinstance(d, CategoryOff):
        off = money.pct_of(sum(ln.gross for ln in lines if ln.category == d.category), d.pct)
    else:
        off = 0
    return money.clamp(off, 0, remaining)


def check_codes(codes, strict: bool) -> None:
    """Raises Rejected("unknown code CODE") for the first unknown code, when strict."""
    if strict:
        for c in normalize(codes):
            if lookup(c) is None:
                raise Rejected(f"unknown code {c}")


def apply(order: Order, lines, strict: bool) -> int:
    """The total discount of the order's codes on its priced lines."""
    codes = normalize(order.codes)
    check_codes(codes, strict)
    sub = pricing.subtotal(lines)
    remaining = sub
    for c in codes:
        d = lookup(c)
        if d is None:
            continue
        off = amount(d, lines, remaining)
        remaining -= off
    return sub - remaining


def free_shipping(codes) -> bool:
    """Whether one of the codes gives free standard shipping."""
    return any(isinstance(lookup(c), FreeShipping) for c in normalize(codes))
