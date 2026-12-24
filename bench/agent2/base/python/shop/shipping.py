"""Shipping zones and costs. Pure functions only.

zones.csv is ``region,zone,base,per_kg``; a region without its own row uses the ``*`` row.
Standard shipping costs ``base + per_kg * started kilograms``; express costs twice that; pickup
is free. Standard shipping is also free with the SHIPFREE code or when the goods after discount
come to at least ``free_threshold()``.
"""

from shop import text
from shop.model import DataError, Rejected, Zone


def parse_zones(src: str) -> dict:
    """zones.csv as a map from region to Zone."""
    out = {}
    for line in text.data_lines(src):
        region, zone, base, per_kg = text.fields(line, 4, "zones")
        if region in out:
            raise DataError(f"zones: duplicate region {region}")
        out[region] = Zone(region, zone, text.nat(base, f"zones {region} base"),
                           text.nat(per_kg, f"zones {region} per_kg"))
    return out


def encode_table(zones: dict) -> str:
    """The zones in zones.csv form, sorted by region: ``parse_zones`` reads it back."""
    rows = ["region,zone,base,per_kg"]
    for region in sorted(zones):
        z = zones[region]
        rows.append(f"{z.region},{z.zone},{z.base},{z.per_kg}")
    return "\n".join(rows) + "\n"


def zone_for(zones: dict, region: str) -> Zone:
    """The zone of a region. Raises Rejected("no shipping zone for REGION")."""
    z = zones.get(region) or zones.get("*")
    if z is None:
        raise Rejected(f"no shipping zone for {region}")
    return z


def free_threshold() -> int:
    """Goods (after discount) from this many cents ship free by standard shipping."""
    return 10000


def kilos(weight_g: int) -> int:
    """Started kilograms: 1 g to 1000 g is 1."""
    return (weight_g + 999) // 1000


def standard_cost(zone: Zone, weight_g: int) -> int:
    """The standard cost of a parcel, before any free shipping."""
    return zone.base + zone.per_kg * kilos(weight_g)


def cost(zone: Zone, weight_g: int, method: str, goods: int, free_code: bool) -> int:
    """The shipping cost of an order."""
    if method == "pickup":
        return 0
    std = standard_cost(zone, weight_g)
    if method == "express":
        return std * 2
    if free_code or goods >= free_threshold():
        return 0
    return std
