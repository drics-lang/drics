"""Order fulfilment across several warehouses."""

import copy
from dataclasses import dataclass, field


@dataclass
class Warehouse:
    name: str
    stock: dict[str, int]    # units on hand per SKU
    shipped: int             # units shipped from this warehouse so far
    reorder: list[str]       # SKUs that have run out here and must be reordered


@dataclass
class Order:
    id: str
    sku: str
    qty: int


def pick(ws: list[Warehouse], o: Order) -> int | None:
    """The index of the first warehouse that holds enough of the order's SKU, or None."""
    for i, w in enumerate(ws):
        if w.stock.get(o.sku, 0) >= o.qty:
            return i
    return None


def ship_all(ws: list[Warehouse], orders: list[Order]) -> tuple[list[Warehouse], list[str]]:
    """Ships the orders in order, each from the first warehouse that holds enough. Orders with a
    quantity of 0 or less are invalid and are not shipped. When a shipment brings a warehouse's
    stock of the SKU to exactly 0, the SKU is added to that warehouse's reorder list (once).
    Returns the updated warehouses (the caller's list is not changed) and the ids of the orders
    that could not be shipped."""
    out = copy.deepcopy(ws)
    failed: list[str] = []
    for o in orders:
        if o.qty <= 0:
            failed.append(o.id)
            continue
        i = pick(out, o)
        if i is None:
            failed.append(o.id)
            continue
        w = out[i]
        w.stock[o.sku] -= o.qty
        w.shipped += o.qty
        if w.stock[o.sku] == 0 and o.sku not in w.reorder:
            w.reorder.append(o.sku)
    return out, failed


def total_stock(ws: list[Warehouse], sku: str) -> int:
    return sum(w.stock.get(sku, 0) for w in ws)


def two() -> list[Warehouse]:
    return [
        Warehouse("north", {"tea": 2}, 0, []),
        Warehouse("south", {"tea": 5, "cup": 1}, 0, []),
    ]


def test_ships_from_the_first_warehouse_with_enough_stock() -> None:
    ws, failed = ship_all(two(), [Order("o1", "tea", 3)])
    assert failed == []
    assert ws[1].stock["tea"] == 2
    assert ws[1].shipped == 3
    assert total_stock(ws, "tea") == 4


def test_orders_that_cannot_ship_are_reported() -> None:
    ws, failed = ship_all(two(), [Order("o1", "cup", 2), Order("o2", "pan", 1)])
    assert failed == ["o1", "o2"]
    assert ws == two()


def test_sku_is_queued_for_reorder_when_stock_reaches_zero() -> None:
    ws = [Warehouse("north", {"tea": 2}, 0, []), Warehouse("south", {"tea": 5, "cup": 1}, 0, [])]
    assert ship_all(ws, [Order("o1", "tea", 2)]) == (
        [Warehouse("north", {"tea": 0}, 2, ["tea"]), Warehouse("south", {"tea": 5, "cup": 1}, 0, [])],
        [],
    )


def test_reorder_entry_is_not_duplicated() -> None:
    ws = [Warehouse("north", {"tea": 2}, 0, []), Warehouse("south", {"tea": 5, "cup": 1}, 0, [])]
    assert ship_all(ws, [Order("o1", "cup", 1), Order("o2", "cup", 1)]) == (
        [Warehouse("north", {"tea": 2}, 0, []), Warehouse("south", {"tea": 5, "cup": 0}, 1, ["cup"])],
        ["o2"],
    )


def test_non_positive_quantities_are_invalid() -> None:
    ws = [Warehouse("north", {"tea": 2}, 0, []), Warehouse("south", {"tea": 5, "cup": 1}, 0, [])]
    assert ship_all(ws, [Order("o1", "tea", 0), Order("o2", "tea", -1)]) == (
        [Warehouse("north", {"tea": 2}, 0, []), Warehouse("south", {"tea": 5, "cup": 1}, 0, [])],
        ["o1", "o2"],
    )
