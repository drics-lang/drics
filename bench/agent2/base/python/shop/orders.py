"""The day's orders: parsing ``orders.csv``. Pure functions only.

A line of orders.csv is ``id,customer,items,codes,ship``: items are ``SKUxQTY`` separated by
``;``, codes are discount codes separated by ``;`` (may be empty), ship is standard, express or
pickup.
"""

from shop import text
from shop.model import DataError, Line, Order

SHIP_METHODS = ("standard", "express", "pickup")


def parse_item(order_id: str, s: str) -> Line:
    """``KB-01x2`` as Line("KB-01", 2). The quantity follows the last ``x`` and is at least 1."""
    i = s.rfind("x")
    if i <= 0:
        raise DataError(f'order {order_id}: bad item "{s}"')
    sku, qty = s[:i], s[i + 1:]
    if qty == "" or any(c not in text.DIGITS for c in qty) or int(qty) == 0:
        raise DataError(f'order {order_id}: bad item "{s}"')
    return Line(sku, int(qty))


def parse_order(line: str) -> Order:
    """One line of orders.csv."""
    oid, customer, items, codes, ship = text.fields(line, 5, "orders")
    if oid == "":
        raise DataError(f"orders: empty id: {line}")
    if ship not in SHIP_METHODS:
        raise DataError(f"order {oid}: unknown shipping {ship}")
    lines = tuple(parse_item(oid, s) for s in items.split(";"))
    return Order(oid, customer, lines, tuple(text.split_list(codes, ";")), ship)


def parse_orders(src: str) -> list:
    """orders.csv as a list of Orders, in file order. Raises DataError on any bad line."""
    out = []
    seen = set()
    for line in text.data_lines(src):
        o = parse_order(line)
        if o.id in seen:
            raise DataError(f"orders: duplicate id {o.id}")
        seen.add(o.id)
        out.append(o)
    return out


def merge_lines(lines) -> tuple:
    """Lines with the same sku added up, in the order each sku first appears."""
    qty = {}
    order = []
    for ln in lines:
        if ln.sku not in qty:
            order.append(ln.sku)
            qty[ln.sku] = 0
        qty[ln.sku] += ln.qty
    return tuple(Line(sku, qty[sku]) for sku in order)


def order_units(order: Order) -> int:
    """Units in an order."""
    return sum(ln.qty for ln in order.lines)
