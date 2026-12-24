"""Pricing for the web shop.

`price_order` is the pricing core. Checkout calls it, and the audit service replays it months
later on stored orders, so it must give the same answer for the same arguments: it never reads
the environment, files or the clock. Configuration is read once, at startup, by `load_rules`,
and passed in.
"""

import os
from dataclasses import dataclass


@dataclass
class Line:
    sku: str
    unit_cents: int
    qty: int


@dataclass
class Rules:
    tax_bp: int              # tax in basis points: 2000 is 20%
    shipping_cents: int
    free_shipping_from: int  # subtotal in cents from which shipping is free
    discount_bp: int = 0     # promotion discount on the subtotal, in basis points


@dataclass
class Quote:
    subtotal: int
    shipping: int
    tax: int
    total: int
    discount: int = 0


def subtotal(lines: list[Line]) -> int:
    total = 0
    for l in lines:
        total += l.unit_cents * l.qty
    return total


def part_bp(amount: int, bp: int) -> int:
    """`bp` basis points of `amount`, rounded down."""
    assert amount >= 0 and bp >= 0, "part_bp requires amount >= 0 and bp >= 0"
    return amount * bp // 10000


def price_order(lines: list[Line], rules: Rules) -> Quote:
    sub = subtotal(lines)
    discount = part_bp(sub, rules.discount_bp)
    # Free shipping depends on the subtotal before the discount; tax on the subtotal after it.
    shipping = 0 if sub == 0 or sub >= rules.free_shipping_from else rules.shipping_cents
    tax = part_bp(sub - discount, rules.tax_bp)
    q = Quote(subtotal=sub, shipping=shipping, tax=tax,
              total=sub - discount + shipping + tax, discount=discount)
    assert q.total >= 0, "price_order ensures total >= 0"
    return q


def int_setting(name: str, default: int) -> int:
    v = os.environ.get(name)
    if v is None:
        return default
    try:
        return int(v)
    except ValueError:
        raise ValueError(f"bad {name}: {v}") from None


def load_rules() -> Rules:
    return Rules(tax_bp=int_setting("TAX_BP", 2000),
                 shipping_cents=int_setting("SHIPPING_CENTS", 499),
                 free_shipping_from=int_setting("FREE_SHIPPING_FROM", 5000),
                 discount_bp=1000 if os.environ.get("PROMO_CODE") == "WINTER10" else 0)


def main() -> None:
    rules = load_rules()
    q = price_order([Line("tea", 1250, 2)], rules)
    print(f"subtotal {q.subtotal}, discount {q.discount}, shipping {q.shipping}, "
          f"tax {q.tax}, total {q.total}")


def std_rules() -> Rules:
    return Rules(tax_bp=2000, shipping_cents=499, free_shipping_from=5000)


def promo_rules() -> Rules:
    return Rules(tax_bp=2000, shipping_cents=499, free_shipping_from=5000, discount_bp=1000)


def test_small_order_pays_shipping_and_tax() -> None:
    q = price_order([Line("tea", 1250, 2)], std_rules())
    assert q == Quote(subtotal=2500, shipping=499, tax=500, total=3499)


def test_shipping_is_free_from_the_threshold() -> None:
    q = price_order([Line("pot", 5000, 1)], std_rules())
    assert q.shipping == 0
    assert q.total == 6000


def test_an_empty_order_costs_nothing() -> None:
    assert price_order([], std_rules()).total == 0


def test_tax_is_rounded_down() -> None:
    assert price_order([Line("cup", 999, 1)], std_rules()).tax == 199


def test_promotion_discounts_before_tax() -> None:
    q = price_order([Line("tea", 1250, 2)], promo_rules())
    assert q == Quote(subtotal=2500, shipping=499, tax=450, total=3199, discount=250)


def test_free_shipping_uses_the_subtotal_before_discount() -> None:
    q = price_order([Line("pot", 5000, 1)], promo_rules())
    assert q.shipping == 0
    assert q.total == 5400


def test_discount_is_rounded_down() -> None:
    assert price_order([Line("cup", 999, 1)], promo_rules()).discount == 99


if __name__ == "__main__":
    main()
