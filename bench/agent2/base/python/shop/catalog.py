"""Products and customers: parsing ``catalog.csv`` and ``customers.csv``, and lookups.

Pure functions only: the texts are read by ``store`` and passed in.
"""

from shop import text
from shop.model import Customer, DataError, Product

TIERS = ("basic", "silver", "gold")


def parse_product(line: str) -> Product:
    """One line of catalog.csv: ``sku,name,category,price,weight_g,tax_class``."""
    sku, name, category, price, weight, tax_class = text.fields(line, 6, "catalog")
    if sku == "":
        raise DataError(f"catalog: empty sku: {line}")
    return Product(sku, name, category, text.nat(price, f"catalog {sku} price"),
                   text.nat(weight, f"catalog {sku} weight_g"), tax_class)


def parse_catalog(src: str) -> dict:
    """catalog.csv as a map from sku to Product. Raises DataError on a bad line or a duplicate."""
    out = {}
    for line in text.data_lines(src):
        p = parse_product(line)
        if p.sku in out:
            raise DataError(f"catalog: duplicate sku {p.sku}")
        out[p.sku] = p
    return out


def parse_customer(line: str) -> Customer:
    """One line of customers.csv: ``id,name,tier,region,exempt``."""
    cid, name, tier, region, exempt = text.fields(line, 5, "customers")
    if tier not in TIERS:
        raise DataError(f"customers: unknown tier {tier} for {cid}")
    if region == "":
        raise DataError(f"customers: no region for {cid}")
    return Customer(cid, name, tier, region, text.yes_no(exempt, f"customers {cid} exempt"))


def parse_customers(src: str) -> dict:
    """customers.csv as a map from id to Customer. Raises DataError on a bad line or a duplicate."""
    out = {}
    for line in text.data_lines(src):
        c = parse_customer(line)
        if c.id in out:
            raise DataError(f"customers: duplicate id {c.id}")
        out[c.id] = c
    return out


def find_product(catalog: dict, sku: str):
    """The product with this sku, or None."""
    return catalog.get(sku)


def find_customer(customers: dict, cid: str):
    """The customer with this id, or None."""
    return customers.get(cid)


def skus_in(catalog: dict, category: str) -> list:
    """The skus of one category, sorted."""
    return sorted(sku for sku, p in catalog.items() if p.category == category)
