"""Loyalty points. Pure functions only.

points.csv is ``customer,points``: each customer's balance before the run (a customer who is not
listed has 0). An accepted order earns one point per whole unit of currency of its goods after
discount (shipping and tax earn nothing); gold customers earn double. Points are added to the
balance in order.
"""

from shop import text
from shop.model import DataError, Receipt


def parse_points(src: str) -> dict:
    """points.csv as a map from customer id to balance."""
    out = {}
    for line in text.data_lines(src):
        cid, pts = text.fields(line, 2, "points")
        if cid in out:
            raise DataError(f"points: duplicate customer {cid}")
        out[cid] = text.nat(pts, f"points {cid}")
    return out


def multiplier(tier: str) -> int:
    """Points per unit of currency, by tier."""
    return 2 if tier == "gold" else 1


def earned(r: Receipt) -> int:
    """The points an accepted order earns."""
    return (r.subtotal - r.discount) // 100 * multiplier(r.tier)


def add(balances: dict, customer: str, points: int) -> dict:
    """The balances after adding points to one customer (a new dict)."""
    out = dict(balances)
    out[customer] = out.get(customer, 0) + points
    return out


def points_event(customer: str, points: int, balance: int) -> str:
    """The audit line of points earned."""
    return f"POINTS {customer} +{points} = {balance}"


def leaders(balances: dict, n: int) -> list:
    """(customer, balance) of the ``n`` largest balances, largest first, ties by id."""
    rows = sorted(balances, key=lambda c: (-balances[c], c))
    return [(c, balances[c]) for c in rows[:n]]
