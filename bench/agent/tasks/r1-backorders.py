CATEGORY = "refactor"
TITLE = "Partial fulfilment with backorders"

PROMPT = """\
Change request from Sales:

"Today an order is rejected when the stock cannot cover one of its lines. Change this to partial
fulfilment:

1. Each line ships min(ordered units, units in stock) and the rest of the line is backordered.
   Lines are taken from the stock in order, so two lines of the same SKU share what is left.
2. Price, discounts and tax apply to the shipped units only. A line that ships 0 units is not on
   the receipt.
3. If no unit of the order ships, the order is rejected with the reason `nothing in stock`.
4. A bad quantity, an unknown SKU or an unknown discount code still rejects the whole order with
   the same reason as today, and a rejected order still leaves the stock unchanged. The checks
   happen in this order: each line's quantity and SKU, in line order; then whether anything
   ships; then the discount codes.
5. Audit log: after an accepted order's ORDER line, write one line per backordered line, in the
   order's line order:  `BACKORDER <order id> <sku> <units>`
6. Report: right after the `Units sold:` section, when there are any backorders, add a section

       Backorders:
         <order id> <sku>: <units>

   one line per backordered line, in the order the orders were read.

Update the existing tests that assume the old behaviour."
"""

ORDERS = """id,customer,items,codes
F600,ann,KB-01x3;MS-03x1,SAVE10
F601,ben,KB-01x2;KB-01x2,
F602,cat,BK-04x5;ST-05x8,STICKERS
F603,dan,KB-01x1,
F604,eve,KB-01x1;ZZ-99x1,
F605,fay,BK-04x1,BOGUS
F606,gus,MS-03x9;CB-02x30,CABLES
F607,hal,BK-04x1;CB-02x1,NOPE
F608,ivy,MS-03x0;KB-01x1,
"""
STOCK = """sku,qty
KB-01,4
MS-03,8
CB-02,20
ST-05,40
BK-04,2
FS-00,100
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "partial", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}},
    {"name": "partial-low", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}, "env": {"SHOP_LOW_STOCK": "10"}},
]

REF = {
    "drics": [
        ("shop.drc", """    total: Int          // subtotal - discount + tax
}""", """    total: Int          // subtotal - discount + tax
    backorders: List<(Str, Int)>    // (sku, units) not shipped, in line order
}"""),
        ("shop.drc", """    if order.lines.is_empty() { return Err("no items") }
    let mut left = stock
    let mut lines: List<PricedLine> = []
    for item in order.lines {
        if item.qty <= 0 { return Err("bad quantity ${item.qty} for ${item.sku}") }
        let p = match find_product(catalog, item.sku) {
            Some(p) => p,
            None => return Err("unknown SKU ${item.sku}"),
        }
        left = reserve(left, item.sku, item.qty)?
        lines.push(price_line(p, item.qty))
    }""", """    if order.lines.is_empty() { return Err("no items") }
    let mut left = stock
    let mut lines: List<PricedLine> = []
    let mut back: List<(Str, Int)> = []
    for item in order.lines {
        if item.qty <= 0 { return Err("bad quantity ${item.qty} for ${item.sku}") }
        let p = match find_product(catalog, item.sku) {
            Some(p) => p,
            None => return Err("unknown SKU ${item.sku}"),
        }
        let ship = min(item.qty, left.get_or(item.sku, 0))
        if ship > 0 {
            left = reserve(left, item.sku, ship)?
            lines.push(price_line(p, ship))
        }
        if ship < item.qty { back.push((item.sku, item.qty - ship)) }
    }
    if lines.is_empty() { return Err("nothing in stock") }"""),
        ("shop.drc", """        tax: t, total: sub - off + t,
    }""", """        tax: t, total: sub - off + t, backorders: back,
    }"""),
        ("shop.drc", """            out.push(receipt_event(r))
""", """            out.push(receipt_event(r))
            for bo in r.backorders { out.push("BACKORDER ${r.order_id} ${bo.0} ${bo.1}") }
"""),
        ("shop.drc", """        out = out + "  ${sku}: ${n}\\n"
    }
    if not b.rejected.is_empty() {""", """        out = out + "  ${sku}: ${n}\\n"
    }
    let mut back = ""
    for r in b.receipts {
        for bo in r.backorders { back = back + "  ${r.order_id} ${bo.0}: ${bo.1}\\n" }
    }
    if not back.is_empty() { out = out + "Backorders:\\n" + back }
    if not b.rejected.is_empty() {"""),
        ("shop.drc", """    expect place_order(test_catalog(), test_stock(), order("A2", "BK-04x3", ""), 800)
        == Err("not enough BK-04: have 2, need 3")""", """    let (r2, left2) = place_order(test_catalog(), test_stock(), order("A2", "BK-04x3", ""), 800)?
    expect r2.backorders == [("BK-04", 1)] and r2.subtotal == 7000 and left2["BK-04"] == 0"""),
        ("shop.drc", """    expect b.receipts.len() == 2 and b.rejected == [("A2", "not enough BK-04: have 1, need 5")]
    expect b.stock["BK-04"] == 0 and b.stock["KB-01"] == 5
    expect batch_events(os, b) == ["ORDER A1 test 3780", "REJECT A2 not enough BK-04: have 1, need 5", "ORDER A3 test 3780"]""",
         """    expect b.receipts.len() == 2 and b.rejected == [("A3", "nothing in stock")]
    expect b.stock["BK-04"] == 0 and b.stock["KB-01"] == 4
    expect batch_events(os, b) == ["ORDER A1 test 3780", "ORDER A2 test 9179", "BACKORDER A2 BK-04 4",
                                   "REJECT A3 nothing in stock"]"""),
        ("shop.drc", """    expect text.contains("Orders: 1 accepted, 1 rejected\\n")
    expect text.contains("Revenue: $66.06 (tax $4.89, discounts $6.79)\\n")""", """    expect text.contains("Orders: 2 accepted, 0 rejected\\n")
    expect text.contains("Backorders:\\n  A2 BK-04: 7\\n")"""),
        ("shop.drc", """    expect text.contains("Units sold:\\n  CB-02: 3\\n  KB-01: 1\\n")""", """    expect text.contains("Units sold:\\n  CB-02: 3\\n  BK-04: 2\\n  KB-01: 1\\n")"""),
        ("shop.drc", """    expect text.contains("Low stock:\\n  BK-04: 2\\n")""", """    expect text.contains("Low stock:\\n  BK-04: 0\\n")"""),
    ],
    "python": [
        ("shop/checkout.py", """    total: int          # subtotal - discount + tax
""", """    total: int          # subtotal - discount + tax
    backorders: list[tuple[str, int]] = field(default_factory=list)  # (sku, units) not shipped
"""),
        ("shop/checkout.py", """    left = stock
    lines: list[PricedLine] = []
    for item in order.lines:
        if item.qty <= 0:
            raise ValueError(f"bad quantity {item.qty} for {item.sku}")
        p = find_product(catalog, item.sku)
        if p is None:
            raise ValueError(f"unknown SKU {item.sku}")
        left = reserve(left, item.sku, item.qty)
        lines.append(price_line(p, item.qty))""", """    left = stock
    lines: list[PricedLine] = []
    back: list[tuple[str, int]] = []
    for item in order.lines:
        if item.qty <= 0:
            raise ValueError(f"bad quantity {item.qty} for {item.sku}")
        p = find_product(catalog, item.sku)
        if p is None:
            raise ValueError(f"unknown SKU {item.sku}")
        ship = min(item.qty, left.get(item.sku, 0))
        if ship > 0:
            left = reserve(left, item.sku, ship)
            lines.append(price_line(p, ship))
        if ship < item.qty:
            back.append((item.sku, item.qty - ship))
    if not lines:
        raise ValueError("nothing in stock")"""),
        ("shop/checkout.py", """                discount=off, tax=t, total=sub - off + t)""", """                discount=off, tax=t, total=sub - off + t, backorders=back)"""),
        ("shop/audit.py", """            out.append(receipt_event(r))
""", """            out.append(receipt_event(r))
            out.extend(f"BACKORDER {r.order_id} {sku} {n}" for sku, n in r.backorders)
"""),
        ("shop/report.py", """        out += f"  {sku}: {n}\\n"
    if b.rejected:""", """        out += f"  {sku}: {n}\\n"
    back = [(r.order_id, sku, n) for r in b.receipts for sku, n in r.backorders]
    if back:
        out += "Backorders:\\n"
        for order_id, sku, n in back:
            out += f"  {order_id} {sku}: {n}\\n"
    if b.rejected:"""),
        ("tests/test_checkout.py", """        with self.assertRaisesRegex(ValueError, "^not enough BK-04: have 2, need 3$"):
            place_order(test_catalog(), test_stock(), order("A2", "BK-04x3", ""), 800)""", """        r2, left2 = place_order(test_catalog(), test_stock(), order("A2", "BK-04x3", ""), 800)
        self.assertEqual((r2.backorders, r2.subtotal, left2["BK-04"]), ([("BK-04", 1)], 7000, 0))"""),
        ("tests/test_checkout.py", """        self.assertEqual(len(b.receipts), 2)
        self.assertEqual(b.rejected, [("A2", "not enough BK-04: have 1, need 5")])
        self.assertEqual((b.stock["BK-04"], b.stock["KB-01"]), (0, 5))
        self.assertEqual(batch_events(os_, b), ["ORDER A1 test 3780", "REJECT A2 not enough BK-04: have 1, need 5",
                                                "ORDER A3 test 3780"])""", """        self.assertEqual(len(b.receipts), 2)
        self.assertEqual(b.rejected, [("A3", "nothing in stock")])
        self.assertEqual((b.stock["BK-04"], b.stock["KB-01"]), (0, 4))
        self.assertEqual(batch_events(os_, b), ["ORDER A1 test 3780", "ORDER A2 test 9179", "BACKORDER A2 BK-04 4",
                                                "REJECT A3 nothing in stock"])"""),
        ("tests/test_checkout.py", """        self.assertIn("Orders: 1 accepted, 1 rejected\\n", text)
        self.assertIn("Revenue: $66.06 (tax $4.89, discounts $6.79)\\n", text)""", """        self.assertIn("Orders: 2 accepted, 0 rejected\\n", text)
        self.assertIn("Backorders:\\n  A2 BK-04: 7\\n", text)"""),
        ("tests/test_checkout.py", """        self.assertIn("Units sold:\\n  CB-02: 3\\n  KB-01: 1\\n", text)""", """        self.assertIn("Units sold:\\n  CB-02: 3\\n  BK-04: 2\\n  KB-01: 1\\n", text)"""),
        ("tests/test_checkout.py", """        self.assertIn("Low stock:\\n  BK-04: 2\\n", text)""", """        self.assertIn("Low stock:\\n  BK-04: 0\\n", text)"""),
    ],
}

HIDDEN_DRICS = ""
HIDDEN_PY = ""
