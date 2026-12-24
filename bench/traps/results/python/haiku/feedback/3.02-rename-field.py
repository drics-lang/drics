"""Shipping labels, prices and the daily manifest for the warehouse."""

from dataclasses import dataclass


@dataclass
class Parcel:
    id: str
    grams: int          # weight in grams
    country: str        # ISO code, such as "DE" or "US"
    value_cents: int    # declared value, for customs


def is_eu(country: str) -> bool:
    return country in ["AT", "BE", "DE", "ES", "FR", "IT", "NL", "PL"]


def price_cents(p: Parcel) -> int:
    """Price in cents: 450 for the first kg, 120 for each further started kg; twice that outside
    the EU; plus 1500 for parcels heavier than 20000 g, added after the doubling."""
    assert p.grams > 0, "price_cents requires grams > 0"
    kg = (p.grams + 999) // 1000
    base = 450 + max(0, kg - 1) * 120
    result = base if is_eu(p.country) else base * 2
    if p.grams > 20000:
        result += 1500
    assert result >= 450, "price_cents ensures result >= 450"
    return result


def kg_text(grams: int) -> str:
    """Grams as kilograms with one decimal, rounded down: 1250 is "1.2 kg"."""
    return f"{grams // 1000}.{grams % 1000 // 100} kg"


def money(cents: int) -> str:
    return f"{cents // 100}.{cents % 100:02d}"


def customs_line(p: Parcel) -> str | None:
    """The customs declaration, needed only for parcels leaving the EU."""
    if is_eu(p.country):
        return None
    net = kg_text(p.grams)
    return f"CUSTOMS {p.id}: {net}, value {money(p.value_cents)} EUR"


def label(p: Parcel) -> list[str]:
    lines = [f"PARCEL {p.id} to {p.country}", "WEIGHT " + kg_text(p.grams), "PRICE " + money(price_cents(p))]
    c = customs_line(p)
    if c is not None:
        lines.append(c)
    return lines


def manifest(parcels: list[Parcel]) -> list[str]:
    """One line per parcel, heaviest first; parcels of equal weight by id."""
    ordered = sorted(parcels, key=lambda p: (-p.grams, p.id))
    return [f"{p.id} {p.grams}g {p.country}" for p in ordered]


def sample() -> Parcel:
    return Parcel(id="p1", grams=1250, country="DE", value_cents=2599)


def test_label_inside_the_eu() -> None:
    assert label(sample()) == ["PARCEL p1 to DE", "WEIGHT 1.2 kg", "PRICE 5.70"]


def test_label_outside_the_eu() -> None:
    assert label(Parcel(id="p9", grams=3400, country="US", value_cents=120000)) == [
        "PARCEL p9 to US",
        "WEIGHT 3.4 kg",
        "PRICE 16.20",
        "CUSTOMS p9: 3.4 kg, value 1200.00 EUR",
    ]


def test_price_per_started_kg() -> None:
    assert price_cents(sample()) == 570
    assert price_cents(Parcel(id="p2", grams=1000, country="FR", value_cents=0)) == 450


def test_heavy_parcel_surcharge() -> None:
    # 20000 g is not heavier than 20000 g: no surcharge
    assert price_cents(Parcel(id="h0", grams=20000, country="DE", value_cents=0)) == 450 + 18 * 120
    # 20001 g is heavier: surcharge of 1500 inside the EU
    assert price_cents(Parcel(id="h1", grams=20001, country="DE", value_cents=0)) == 450 + 20 * 120 + 1500
    # outside the EU the surcharge is added after the doubling
    assert price_cents(Parcel(id="h2", grams=20001, country="US", value_cents=0)) == (450 + 20 * 120) * 2 + 1500


def test_manifest_is_heaviest_first() -> None:
    a = Parcel(id="a", grams=500, country="DE", value_cents=0)
    b = Parcel(id="b", grams=900, country="DE", value_cents=0)
    assert manifest([a, b]) == ["b 900g DE", "a 500g DE"]
