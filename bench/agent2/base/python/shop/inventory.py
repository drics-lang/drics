"""Stock levels: parsing ``stock.csv``, all-or-nothing reservation, low stock.

Pure functions only. A stock is a dict from sku to StockItem and is never changed in place:
``reserve`` returns a new one.
"""

from shop import text
from shop.model import DataError, Line, Rejected, StockItem


def parse_stock(src: str) -> dict:
    """stock.csv (``sku,units,reorder_at``) as a map from sku to StockItem."""
    out = {}
    for line in text.data_lines(src):
        sku, units, reorder = text.fields(line, 3, "stock")
        if sku in out:
            raise DataError(f"stock: duplicate sku {sku}")
        out[sku] = StockItem(sku, text.nat(units, f"stock {sku} units"),
                             text.nat(reorder, f"stock {sku} reorder_at"))
    return out


def available(stock: dict, sku: str) -> int:
    """Units in stock of ``sku`` (0 for a sku the stock does not list)."""
    item = stock.get(sku)
    return item.units if item is not None else 0


def needed(lines) -> list:
    """Units needed per sku as Lines, adding up lines with the same sku, in the order first seen."""
    skus, qty = [], {}
    for ln in lines:
        if ln.sku not in qty:
            skus.append(ln.sku)
            qty[ln.sku] = 0
        qty[ln.sku] += ln.qty
    return [Line(sku, qty[sku]) for sku in skus]


def reserve(stock: dict, lines) -> dict:
    """The stock after taking every line, all or nothing.

    Raises Rejected("out of stock: SKU (have H, need N)") for the first sku that is short.
    """
    need = needed(lines)
    for ln in need:
        have = available(stock, ln.sku)
        if have < ln.qty:
            raise Rejected(f"out of stock: {ln.sku} (have {have}, need {ln.qty})")
    out = dict(stock)
    for ln in need:
        item = out[ln.sku]
        out[ln.sku] = StockItem(ln.sku, item.units - ln.qty, item.reorder_at)
    return out


def low_stock(stock: dict) -> list:
    """Items at or below their reorder level, sorted by sku."""
    return [stock[s] for s in sorted(stock) if stock[s].units <= stock[s].reorder_at]


def total_units(stock: dict) -> int:
    """All units in stock."""
    return sum(item.units for item in stock.values())
