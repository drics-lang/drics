"""Fraud and risk review of placed orders. Pure functions only.

Every placed order gets a risk score; an order whose score reaches ``hold_at()`` is held for
review: the job rejects it with the reason ``held for review (score N)`` and does not take its
stock. The rules, which add up:

    +40  a basic customer ordering at least 300.00 in total
    +30  express shipping to the international zone
    +20  more than three discount codes
    +25  a line of 20 units or more
"""

from shop import shipping
from shop.model import Context, Order, Receipt


def hold_at() -> int:
    """The score from which an order is held."""
    return 50


def rules(ctx: Context, order: Order, r: Receipt) -> list:
    """(points, name) of every rule the order meets, in the order of the module docstring."""
    out = []
    if r.tier == "basic" and r.total >= 30000:
        out.append((40, "large basic order"))
    if order.ship == "express":
        zone = ctx.zones.get(r.region) or ctx.zones.get("*")
        if zone is not None and zone.zone == "intl":
            out.append((30, "express abroad"))
    if len(order.codes) > 3:
        out.append((20, "many codes"))
    if any(ln.qty >= 20 for ln in r.lines):
        out.append((25, "bulk line"))
    return out


def score(ctx: Context, order: Order, r: Receipt) -> int:
    """The order's risk score."""
    return sum(p for p, _ in rules(ctx, order, r))


def held(ctx: Context, order: Order, r: Receipt):
    """The reason the order is held, or None."""
    s = score(ctx, order, r)
    if s >= hold_at():
        return f"held for review (score {s})"
    return None


def explain(ctx: Context, order: Order, r: Receipt) -> str:
    """The rules an order met, for people: ``express abroad +30, bulk line +25``."""
    rs = rules(ctx, order, r)
    if not rs:
        return "no risk rules met"
    return ", ".join(f"{name} +{p}" for p, name in rs)


def risk_event(order_id: str, s: int) -> str:
    """The audit line of a held order."""
    return f"HOLD {order_id} {s}"


def zone_name(ctx: Context, region: str) -> str:
    """The shipping zone's name for a region, or ``none``."""
    try:
        return shipping.zone_for(ctx.zones, region).zone
    except Exception:
        return "none"
