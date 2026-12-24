from dataclasses import dataclass


@dataclass
class Product:
    sku: str
    price: int
    category: str


@dataclass
class PercentOff:
    percent: int
    category: str


@dataclass
class AmountOff:
    amount: int
    min_subtotal: int


Deal = PercentOff | AmountOff


@dataclass
class Coupon:
    code: str
    deal: Deal


@dataclass
class Receipt:
    lines: list[str]
    subtotal: int
    discount: int
    tax: int
    total: int


def format_cents(c: int) -> str:
    sign = "-" if c < 0 else ""
    c = abs(c)
    return f"{sign}{c // 100}.{c % 100:02d}"


def _order(catalog, cart):
    known = {p.sku: p for p in catalog}
    qty = {}
    for n, line in enumerate(cart, 1):
        w = [x for x in line.split(" ") if x != ""]
        if len(w) != 2 or not (1 <= len(w[1]) <= 4 and all("0" <= c <= "9" for c in w[1])) or int(w[1]) == 0:
            raise ValueError(f"line {n}: bad line")
        if w[0] not in known:
            raise ValueError(f"line {n}: unknown sku {w[0]}")
        qty[w[0]] = qty.get(w[0], 0) + int(w[1])
    return known, qty


def parse_cart(catalog: list[Product], cart: list[str]) -> dict[str, int]:
    return _order(catalog, cart)[1]


def price_cart(catalog: list[Product], cart: list[str], coupons: list[Coupon], codes: list[str],
               rates: dict[str, int]) -> Receipt:
    known, qty = _order(catalog, cart)
    subtotal = sum(known[s].price * q for s, q in qty.items())
    book = {}
    for c in coupons:
        book.setdefault(c.code, c)
    used = []
    seen = set()
    for code in codes:
        if code not in book:
            raise ValueError(f"unknown coupon {code}")
        if code in seen:
            raise ValueError(f"duplicate coupon {code}")
        seen.add(code)
        d = book[code].deal
        if isinstance(d, AmountOff) and subtotal < d.min_subtotal:
            raise ValueError(f"coupon {code} needs a subtotal of {format_cents(d.min_subtotal)}")
        used.append(d)
    lines = []
    line_disc = 0
    tax = 0
    for sku, q in qty.items():
        p = known[sku]
        amount = p.price * q
        pct = max([d.percent for d in used if isinstance(d, PercentOff) and d.category in ("", p.category)],
                  default=0)
        disc = amount * pct // 100
        line_disc += disc
        tax += ((amount - disc) * rates.get(p.category, 0) + 5000) // 10000
        text = f"{sku} x{q} {format_cents(amount)}"
        if disc > 0:
            text += f" (-{format_cents(disc)})"
        lines.append(text)
    fixed = min(sum(d.amount for d in used if isinstance(d, AmountOff)), subtotal - line_disc)
    discount = line_disc + fixed
    return Receipt(lines, subtotal, discount, tax, subtotal - discount + tax)
