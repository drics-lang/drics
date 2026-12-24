"""The records the other modules share, and the two error types.

Every record is a frozen dataclass: values are never changed in place, a changed copy is made
with ``dataclasses.replace``. Amounts are whole cents (int); weights are grams.
"""

from __future__ import annotations

from dataclasses import dataclass


class DataError(ValueError):
    """A data file or setting that cannot be parsed. The job stops with this message."""


class Rejected(Exception):
    """An order that cannot be placed. The job rejects that order and goes on with the next."""

    def __init__(self, reason: str):
        super().__init__(reason)
        self.reason = reason


@dataclass(frozen=True)
class Product:
    sku: str
    name: str
    category: str
    price: int          # list price of one unit, cents
    weight_g: int       # weight of one unit, grams
    tax_class: str      # std, reduced, books, exempt, ...


@dataclass(frozen=True)
class Customer:
    id: str
    name: str
    tier: str           # basic, silver or gold
    region: str         # NY, CA, ... (a key of the tax and zone tables)
    exempt: bool        # tax-exempt customers pay no tax at all


@dataclass(frozen=True)
class StockItem:
    sku: str
    units: int
    reorder_at: int     # reorder when units fall to this level or below


@dataclass(frozen=True)
class Line:
    sku: str
    qty: int


@dataclass(frozen=True)
class Order:
    id: str
    customer: str
    lines: tuple        # tuple[Line, ...]
    codes: tuple        # tuple[str, ...], as written in the file
    ship: str           # standard, express or pickup


@dataclass(frozen=True)
class PricedLine:
    sku: str
    name: str
    category: str
    qty: int
    unit: int           # unit price after the tier and bulk reductions
    gross: int          # unit * qty
    tax_class: str
    weight_g: int       # weight of the whole line


@dataclass(frozen=True)
class TaxRate:
    region: str         # a region, or "*" for every region without its own rate
    tax_class: str
    bps: int            # basis points: 875 is 8.75%


@dataclass(frozen=True)
class Zone:
    region: str
    zone: str
    base: int           # cents for the first kilogram or less
    per_kg: int         # cents per started kilogram


@dataclass(frozen=True)
class Context:
    """Everything an order is priced against, parsed once per run."""
    catalog: dict       # sku -> Product
    customers: dict     # id -> Customer
    rates: tuple        # tuple[TaxRate, ...]
    zones: dict         # region -> Zone
    strict: bool        # reject orders with unknown discount codes (else ignore the code)


@dataclass(frozen=True)
class Receipt:
    order_id: str
    customer_id: str
    customer_name: str
    tier: str
    region: str
    lines: tuple        # tuple[PricedLine, ...]
    subtotal: int
    discount: int
    shipping: int
    tax: int
    total: int          # subtotal - discount + shipping + tax


@dataclass(frozen=True)
class Placed:
    """A placed order: its receipt and the stock that is left."""
    receipt: Receipt
    stock: dict         # sku -> StockItem


@dataclass(frozen=True)
class Reject:
    order_id: str
    reason: str


@dataclass(frozen=True)
class Invoice:
    number: int
    order_id: str
    customer_name: str
    tier: str
    net: int            # total without tax
    tax: int
    total: int
    due_days: int
    installments: tuple  # tuple[int, ...], amounts that add up to total
