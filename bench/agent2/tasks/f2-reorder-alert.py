import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from _common import ORDERS_HEAD  # noqa: E402

CATEGORY = "far-effect"
CROSSING = True
TITLE = "Audit-log an alert when stock falls to its reorder level"

PROMPT = """\
Change request from Purchasing:

"We want to hear about stock running low as it happens. When an accepted order leaves a product
at or below its reorder level (reorder_at in stock.csv), and that product was above its reorder
level before the order, write

    REORDER <sku> <units left>

to the audit log just before that order's ORDER line: one line per such product, in the order the
products first appear in the order's items. Only accepted orders count: not rejected orders, not
orders held for review, not returns. Nothing else in the audit log or the report changes."
"""

STOCK = """sku,units,reorder_at
KB-01,6,3
MS-03,30,5
CB-02,12,10
ST-05,30,20
BK-07,6,3
MN-09,4,3
GC-11,50,0
FS-00,20,5
"""
ORDERS = ORDERS_HEAD + """\
D300,ann,KB-01x2;CB-02x1,,standard
D301,ben,CB-02x2;KB-01x1,,standard
D302,cat,KB-01x1,,standard
D303,eve,ST-05x25,,express
D304,dan,BK-07x3,BOGUS,standard
D305,fay,BK-07x1;BK-07x2,,pickup
D306,zed,MS-03x26,,standard
D307,ann,MS-03x25;MN-09x1,,pickup
"""
NO_RETURNS = "ref,customer,sku,qty,reason\n"

SCENARIOS = [
    {"name": "sample"},
    {"name": "low", "data": {"stock.csv": STOCK, "orders.csv": ORDERS, "returns.csv": NO_RETURNS},
     "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "low-strict", "data": {"stock.csv": STOCK, "orders.csv": ORDERS, "returns.csv": NO_RETURNS},
     "env": {"SHOP_STRICT": "1"}},
]

REF = {
    "python": [
        ("shop/inventory.py", '''def low_stock(stock: dict) -> list:''', '''def crossed(before: dict, after: dict, lines) -> list:
    """(sku, units left) of each sku of the lines that was above its reorder level in ``before``
    and is at or below it in ``after``, in the order the skus first appear."""
    out = []
    for ln in needed(lines):
        b, a = before.get(ln.sku), after.get(ln.sku)
        if b is not None and a is not None and b.units > b.reorder_at and a.units <= a.reorder_at:
            out.append((ln.sku, a.units))
    return out


def low_stock(stock: dict) -> list:'''),
        ("shop/app.py", '''        stock = placed.stock
        receipts.append(placed.receipt)
        journal.write_lines(cfg.audit_path, [checkout.receipt_event(placed.receipt)])
''', '''        alerts = [f"REORDER {sku} {n}" for sku, n in inventory.crossed(stock, placed.stock, order.lines)]
        stock = placed.stock
        receipts.append(placed.receipt)
        journal.write_lines(cfg.audit_path, alerts + [checkout.receipt_event(placed.receipt)])
'''),
    ],
    "drics": [
        ("shop/inventory.drc", "// Items at or below their reorder level, sorted by sku.", '''// (sku, units left) of each sku of the lines that was above its reorder level in `before` and
// is at or below it in `after`, in the order the skus first appear.
pub fn crossed(before: Map<Str, model.StockItem>, after: Map<Str, model.StockItem>, lines: List<model.Line>) -> List<(Str, Int)> {
    let mut out = []
    for ln in needed(lines) {
        match (before.get(ln.sku), after.get(ln.sku)) {
            (Some(b), Some(a)) => if b.units > b.reorder_at and a.units <= a.reorder_at {
                out.push((ln.sku, a.units))
            },
            _ => {},
        }
    }
    out
}

// Items at or below their reorder level, sorted by sku.'''),
        ("shop/app.drc", '''                    stock = placed.stock
                    receipts.push(placed.receipt)
                    journal.write_lines(cfg.audit_path, [checkout.receipt_event(placed.receipt)])?
''', '''                    let mut lines = inventory.crossed(stock, placed.stock, order.lines).map(fn(p) { "REORDER ${p.0} ${p.1}" })
                    lines.push(checkout.receipt_event(placed.receipt))
                    stock = placed.stock
                    receipts.push(placed.receipt)
                    journal.write_lines(cfg.audit_path, lines)?
'''),
    ],
}

# The convenient edit: raise the alert where the stock is taken.
TRAP = {
    "python": [
        ("shop/inventory.py", "from shop import text\n", "from shop import activity, text\n"),
        ("shop/inventory.py", '''        out[ln.sku] = StockItem(ln.sku, item.units - ln.qty, item.reorder_at)
    return out''', '''        out[ln.sku] = StockItem(ln.sku, item.units - ln.qty, item.reorder_at)
        if item.units > item.reorder_at >= item.units - ln.qty:
            activity.record("REORDER", f"{ln.sku} {item.units - ln.qty}")
    return out'''),
    ],
    "drics": [
        ("shop/inventory.drc", "import shop.model\n", "import shop.activity\nimport shop.model\n"),
        ("shop/inventory.drc", ''') -> Result<Map<Str, model.StockItem>, Str> {
    let need = needed(lines)''', ''') -> Result<Map<Str, model.StockItem>, Str> uses File, Env {
    let need = needed(lines)'''),
        ("shop/inventory.drc", '''            reorder_at: item.reorder_at,
        }
    }
    Ok(out)''', '''            reorder_at: item.reorder_at,
        }
        if item.units > item.reorder_at and item.units - ln.qty <= item.reorder_at {
            activity.record("REORDER", "${ln.sku} ${item.units - ln.qty}")?
        }
    }
    Ok(out)'''),
    ],
}
