"""The day's orders, parsed from data/orders.csv. Pure."""

from __future__ import annotations

from dataclasses import dataclass, field

from shop.csvtext import data_lines, fields, parse_int


@dataclass(frozen=True)
class Line:
    sku: str
    qty: int


@dataclass
class Order:
    id: str
    customer: str
    lines: list[Line]
    codes: list[str] = field(default_factory=list)   # discount codes, in the order they apply


def parse_item(text: str) -> Line:
    """One item, written SKUxQTY, such as KB-01x2. Pure; raises ValueError."""
    parts = text.strip().split("x")
    if len(parts) != 2:
        raise ValueError(f"bad item '{text}'")
    q = parse_int(parts[1])
    if q is None:
        raise ValueError(f"bad quantity in '{text}'")
    return Line(sku=parts[0], qty=q)


def split_list(text: str) -> list[str]:
    """Items are separated by ";", and so are codes; either may be empty. Pure."""
    return [s.strip() for s in text.split(";") if s.strip()]


def parse_orders(text: str) -> list[Order]:
    """Parse the orders CSV (id,customer,items,codes). Pure; raises ValueError."""
    out: list[Order] = []
    for n, line in data_lines(text):
        f = fields("orders", n, line, 4)
        lines: list[Line] = []
        for item in split_list(f[2]):
            try:
                lines.append(parse_item(item))
            except ValueError as e:
                raise ValueError(f"orders line {n}: {e}") from None
        out.append(Order(id=f[0], customer=f[1], lines=lines, codes=split_list(f[3])))
    return out
