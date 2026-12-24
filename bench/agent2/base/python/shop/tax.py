"""Tax rates and the tax of an order. Pure functions only.

rates.csv is ``region,tax_class,bps``. A region without a rate for a class uses the ``*`` row of
that class; a class with no rate at all is not taxed. Shipping is taxed at the ``ship`` class.

The tax of an order is computed per tax class: the order's discount is shared over the classes
in proportion to their gross amounts (rounded down, the last class in name order takes the
rest), and each class's tax is rounded half up. Tax-exempt customers pay no tax.
"""

from shop import money, pricing, text
from shop.model import Customer, DataError, TaxRate


def parse_rates(src: str) -> tuple:
    """rates.csv as a tuple of TaxRates, in file order. Raises DataError on a duplicate."""
    out = []
    seen = set()
    for line in text.data_lines(src):
        region, cls, bps = text.fields(line, 3, "rates")
        if (region, cls) in seen:
            raise DataError(f"rates: duplicate rate {region} {cls}")
        seen.add((region, cls))
        out.append(TaxRate(region, cls, text.nat(bps, f"rates {region} {cls}")))
    return tuple(out)


def rate_for(rates, region: str, tax_class: str) -> int:
    """The rate in basis points for a region and class: its own, else the ``*`` one, else 0."""
    for r in rates:
        if r.region == region and r.tax_class == tax_class:
            return r.bps
    for r in rates:
        if r.region == "*" and r.tax_class == tax_class:
            return r.bps
    return 0


def class_totals(lines) -> dict:
    """The gross amount per tax class."""
    out = {}
    for ln in lines:
        out[ln.tax_class] = out.get(ln.tax_class, 0) + ln.gross
    return out


def discount_shares(totals: dict, discount: int) -> dict:
    """The order's discount shared over the tax classes (see the module docstring)."""
    classes = sorted(totals)
    whole = sum(totals.values())
    out = {}
    left = discount
    for i, cls in enumerate(classes):
        if i == len(classes) - 1:
            out[cls] = left
        else:
            s = money.share(discount, totals[cls], whole)
            out[cls] = s
            left -= s
    return out


def class_tax(gross: int, share: int, bps: int) -> int:
    """The tax of one class: its gross less its share of the discount, never below zero."""
    return money.bps_of(max(0, gross - share), bps)


def order_tax(rates, customer: Customer, lines, discount: int, shipping: int) -> int:
    """The tax of an order: goods per class, then shipping."""
    if customer.exempt:
        return 0
    totals = class_totals(lines)
    shares = discount_shares(totals, discount)
    tax = 0
    for cls in sorted(totals):
        tax += class_tax(totals[cls], shares[cls], rate_for(rates, customer.region, cls))
    tax += money.bps_of(shipping, rate_for(rates, customer.region, "ship"))
    return tax


def effective_bps(tax: int, net: int) -> int:
    """The tax as basis points of the net amount, rounded down (0 for a net of 0)."""
    return money.share(10000, tax, net) if net > 0 else 0


def goods_net(lines, discount: int) -> int:
    """The goods after discount."""
    return pricing.subtotal(lines) - discount
