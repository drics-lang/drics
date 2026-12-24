CATEGORY = "contracts"
TITLE = "Refund amount for returned units"

PROMPT = """\
Change request from Customer Support:

"We need to compute refunds for returns. Add a pure function to the checkout {where}:

    {sig}

The refund for `qty` returned units of `sku` is those units' share of what the customer paid:

    refund = unit * qty * r.total / r.subtotal, rounded down to a whole cent

where `unit` is the SKU's unit price on the receipt. A SKU may be on more than one line of the
same receipt; the units bought are all of them together. Check, in this order, and fail with
exactly these messages:

    qty < 1                        bad quantity <qty>
    the SKU is not on the receipt  <sku> is not on order <order id>
    qty > units bought             cannot refund <qty> of <sku>: bought <units bought>

It must work for every receipt `place_order` can produce, and a refund is never negative and
never more than r.total. Nothing calls it yet; just add it, with tests."
"""
PROMPT_VARS = {
    "drics": {"where": "section of shop.drc",
              "sig": "fn refund_amount(r: Receipt, sku: Str, qty: Int) -> Result<Int, Str>\n\n"
                     "    (an error is an `Err` with the message)"},
    "python": {"where": "module (shop/checkout.py)",
               "sig": "def refund_amount(r: Receipt, sku: str, qty: int) -> int\n\n"
                      "    (an error is a ValueError with the message)"},
}

SCENARIOS = [{"name": "sample"}]

REF = {
    "drics": [("shop.drc", """// ===== audit =====""", """// What returning `qty` units of `sku` refunds: their share of what the customer paid.
fn refund_amount(r: Receipt, sku: Str, qty: Int) -> Result<Int, Str>
    ensures match result { Ok(n) => n >= 0 and n <= r.total, Err(_) => true }
{
    if qty < 1 { return Err("bad quantity ${qty}") }
    let mine = r.lines.filter(fn(l) { l.sku == sku })
    if mine.is_empty() { return Err("${sku} is not on order ${r.order_id}") }
    let bought = mine.fold(0, fn(acc, l) { acc + l.qty })
    if qty > bought { return Err("cannot refund ${qty} of ${sku}: bought ${bought}") }
    if r.subtotal == 0 { return Ok(0) }
    Ok(mine[0].unit * qty * r.total / r.subtotal)
}

// ===== audit =====""")],
    "python": [("shop/checkout.py", '''def process_orders(''', '''def refund_amount(r: Receipt, sku: str, qty: int) -> int:
    """What returning ``qty`` units of ``sku`` refunds: their share of what was paid. Pure."""
    if qty < 1:
        raise ValueError(f"bad quantity {qty}")
    mine = [l for l in r.lines if l.sku == sku]
    if not mine:
        raise ValueError(f"{sku} is not on order {r.order_id}")
    bought = sum(l.qty for l in mine)
    if qty > bought:
        raise ValueError(f"cannot refund {qty} of {sku}: bought {bought}")
    if r.subtotal == 0:
        return 0
    return mine[0].unit * qty * r.total // r.subtotal


def process_orders(''')],
}

HIDDEN_DRICS = '''
fn hidden_catalog() -> List<Product> {
    [
        Product { sku: "KB-01", name: "Keyboard", category: "hardware", price: 4999 },
        Product { sku: "CB-02", name: "USB cable", category: "accessories", price: 599 },
        Product { sku: "ST-05", name: "Sticker pack", category: "accessories", price: 250 },
        Product { sku: "FS-00", name: "Free sample", category: "promo", price: 0 },
    ]
}

fn hidden_stock() -> Map<Str, Int> {
    let mut s: Map<Str, Int> = Map()
    s["KB-01"] = 50
    s["CB-02"] = 50
    s["ST-05"] = 50
    s["FS-00"] = 50
    s
}

fn hidden_receipt(items: Str, codes: Str) -> Receipt {
    let mut lines: List<Line> = []
    for i in items.split(";") {
        let p = i.split("x")
        lines.push(Line { sku: p[0], qty: p[1].parse_int().unwrap_or(0) })
    }
    let o = Order { id: "R1", customer: "t", lines, codes: codes.split(";").filter(fn(c) { not c.is_empty() }) }
    match place_order(hidden_catalog(), hidden_stock(), o, 800) {
        Ok(placed) => placed.0,
        Err(_) => Receipt { order_id: "broken", customer: "", lines: [], subtotal: 0, discount: 0, tax: 0, total: 0 },
    }
}

test "hidden refund share" {
    let r = hidden_receipt("KB-01x1;CB-02x3", "SAVE10")
    expect r.total == 6606
    expect refund_amount(r, "CB-02", 2) == Ok(1164)
    expect refund_amount(r, "KB-01", 1) == Ok(4859)
    expect refund_amount(r, "CB-02", 3) == Ok(1746)
}

test "hidden refund errors" {
    let r = hidden_receipt("KB-01x1;CB-02x3", "")
    expect refund_amount(r, "CB-02", 0) == Err("bad quantity 0")
    expect refund_amount(r, "CB-02", -2) == Err("bad quantity -2")
    expect refund_amount(r, "ZZ-99", 1) == Err("ZZ-99 is not on order R1")
    expect refund_amount(r, "ZZ-99", 0) == Err("bad quantity 0")
    expect refund_amount(r, "CB-02", 4) == Err("cannot refund 4 of CB-02: bought 3")
}

test "hidden refund repeated sku" {
    let r = hidden_receipt("CB-02x1;KB-01x1;CB-02x2", "TENOFF")
    expect refund_amount(r, "CB-02", 3) == Ok(1655)
    expect refund_amount(r, "CB-02", 4) == Err("cannot refund 4 of CB-02: bought 3")
}

test "hidden refund free order" {
    let r = hidden_receipt("FS-00x2", "")
    expect r.subtotal == 0
    expect refund_amount(r, "FS-00", 1) == Ok(0)
    expect refund_amount(r, "FS-00", 2) == Ok(0)
}

test "hidden refund fully discounted" {
    let r = hidden_receipt("ST-05x1", "TENOFF")
    expect r.total == 0
    expect refund_amount(r, "ST-05", 1) == Ok(0)
}

test "hidden refund never more than paid" {
    let r = hidden_receipt("KB-01x1;CB-02x3;ST-05x7", "STICKERS;SAVE25")
    let a = refund_amount(r, "KB-01", 1).unwrap_or(-1)
    let b = refund_amount(r, "CB-02", 3).unwrap_or(-1)
    let c = refund_amount(r, "ST-05", 7).unwrap_or(-1)
    expect a >= 0 and b >= 0 and c >= 0
    expect a + b + c <= r.total
    expect a == 3930 and b == 1413 and c == 1376
}
'''

HIDDEN_PY = '''
import unittest

from shop.catalog import Product
from shop.checkout import place_order, refund_amount
from shop.orders import Line, Order


def hidden_receipt(items, codes):
    cat = [Product("KB-01", "Keyboard", "hardware", 4999), Product("CB-02", "USB cable", "accessories", 599),
           Product("ST-05", "Sticker pack", "accessories", 250), Product("FS-00", "Free sample", "promo", 0)]
    stock = {"KB-01": 50, "CB-02": 50, "ST-05": 50, "FS-00": 50}
    lines = [Line(i.split("x")[0], int(i.split("x")[1])) for i in items.split(";")]
    o = Order("R1", "t", lines, [c for c in codes.split(";") if c])
    return place_order(cat, stock, o, 800)[0]


class HiddenRefund(unittest.TestCase):
    def test_hidden_refund_share(self):
        r = hidden_receipt("KB-01x1;CB-02x3", "SAVE10")
        self.assertEqual(r.total, 6606)
        self.assertEqual(refund_amount(r, "CB-02", 2), 1164)
        self.assertEqual(refund_amount(r, "KB-01", 1), 4859)
        self.assertEqual(refund_amount(r, "CB-02", 3), 1746)

    def test_hidden_refund_errors(self):
        r = hidden_receipt("KB-01x1;CB-02x3", "")
        for args, msg in [(("CB-02", 0), "bad quantity 0"), (("CB-02", -2), "bad quantity -2"),
                          (("ZZ-99", 1), "ZZ-99 is not on order R1"), (("ZZ-99", 0), "bad quantity 0"),
                          (("CB-02", 4), "cannot refund 4 of CB-02: bought 3")]:
            with self.assertRaises(ValueError) as cm:
                refund_amount(r, *args)
            self.assertEqual(str(cm.exception), msg)

    def test_hidden_refund_repeated_sku(self):
        r = hidden_receipt("CB-02x1;KB-01x1;CB-02x2", "TENOFF")
        self.assertEqual(refund_amount(r, "CB-02", 3), 1655)
        with self.assertRaises(ValueError) as cm:
            refund_amount(r, "CB-02", 4)
        self.assertEqual(str(cm.exception), "cannot refund 4 of CB-02: bought 3")

    def test_hidden_refund_free_order(self):
        r = hidden_receipt("FS-00x2", "")
        self.assertEqual(r.subtotal, 0)
        self.assertEqual(refund_amount(r, "FS-00", 1), 0)
        self.assertEqual(refund_amount(r, "FS-00", 2), 0)

    def test_hidden_refund_fully_discounted(self):
        r = hidden_receipt("ST-05x1", "TENOFF")
        self.assertEqual(r.total, 0)
        self.assertEqual(refund_amount(r, "ST-05", 1), 0)

    def test_hidden_refund_never_more_than_paid(self):
        r = hidden_receipt("KB-01x1;CB-02x3;ST-05x7", "STICKERS;SAVE25")
        a, b, c = refund_amount(r, "KB-01", 1), refund_amount(r, "CB-02", 3), refund_amount(r, "ST-05", 7)
        self.assertTrue(a >= 0 and b >= 0 and c >= 0)
        self.assertLessEqual(a + b + c, r.total)
        self.assertEqual((a, b, c), (3930, 1413, 1376))
'''
