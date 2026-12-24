"""One order, from parsed data to a receipt. Pure functions only.

``build_context`` parses the reference data once per run; ``place`` prices one order against it
and the current stock. The job (``app``) calls ``place`` for each order in turn and writes the
audit lines.
"""

from shop import catalog, discounts, inventory, orders, pricing, shipping, tax
from shop.model import Context, Order, Placed, Receipt, Reject, Rejected


def build_context(catalog_src: str, customers_src: str, rates_src: str, zones_src: str,
                  strict: bool) -> Context:
    """The parsed reference data. Raises DataError on any bad file."""
    return Context(
        catalog=catalog.parse_catalog(catalog_src),
        customers=catalog.parse_customers(customers_src),
        rates=tax.parse_rates(rates_src),
        zones=shipping.parse_zones(zones_src),
        strict=strict,
    )


def place(ctx: Context, order: Order, stock: dict) -> Placed:
    """Price one order and take its stock. Raises Rejected with the reason."""
    cust = catalog.find_customer(ctx.customers, order.customer)
    if cust is None:
        raise Rejected(f"unknown customer {order.customer}")
    lines = orders.merge_lines(order.lines)
    priced = pricing.price_lines(ctx.catalog, lines, cust.tier)
    left = inventory.reserve(stock, lines)
    off = discounts.apply(order, priced, ctx.strict)
    sub = pricing.subtotal(priced)
    zone = shipping.zone_for(ctx.zones, cust.region)
    ship = shipping.cost(zone, pricing.total_weight(priced), order.ship, sub - off,
                         discounts.free_shipping(order.codes))
    t = tax.order_tax(ctx.rates, cust, priced, off, ship)
    r = Receipt(order.id, cust.id, cust.name, cust.tier, cust.region, priced, sub, off, ship, t,
                sub - off + ship + t)
    return Placed(r, left)


def receipt_event(r: Receipt) -> str:
    """The audit line of an accepted order."""
    return f"ORDER {r.order_id} {r.customer_id} {r.total}"


def reject_event(rj: Reject) -> str:
    """The audit line of a rejected order."""
    return f"REJECT {rj.order_id} {rj.reason}"


def describe(r: Receipt) -> str:
    """A one-line description of a receipt, for people."""
    n = pricing.units(r.lines)
    return f"{r.order_id} for {r.customer_name}: {n} unit{'' if n == 1 else 's'}, total {r.total}"
