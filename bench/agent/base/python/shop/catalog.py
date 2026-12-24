"""Products, parsed from data/catalog.csv. Pure."""

from __future__ import annotations

from dataclasses import dataclass

from shop.csvtext import data_lines, fields, parse_int


@dataclass(frozen=True)
class Product:
    sku: str
    name: str
    category: str
    price: int          # cents per unit, >= 0


def parse_catalog(text: str) -> list[Product]:
    """Parse the catalog CSV (sku,name,category,price_cents). Pure; raises ValueError."""
    out: list[Product] = []
    for n, line in data_lines(text):
        f = fields("catalog", n, line, 4)
        price = parse_int(f[3])
        if price is None:
            raise ValueError(f"catalog line {n}: bad price '{f[3]}'")
        if price < 0:
            raise ValueError(f"catalog line {n}: negative price")
        if find_product(out, f[0]) is not None:
            raise ValueError(f"catalog line {n}: duplicate SKU {f[0]}")
        out.append(Product(sku=f[0], name=f[1], category=f[2], price=price))
    return out


def find_product(catalog: list[Product], sku: str) -> Product | None:
    """The product with this SKU, or None. Pure."""
    for p in catalog:
        if p.sku == sku:
            return p
    return None
