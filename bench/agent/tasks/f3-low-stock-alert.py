CATEGORY = "far-effect"
TITLE = "Audit a SKU when an order takes it below the low-stock threshold"

PROMPT = """\
Change request from the warehouse team:

"We want to know which order took a product below the low-stock threshold (the SHOP_LOW_STOCK
setting). When an accepted order takes a SKU's stock from at or above the threshold to below it,
write this line to the audit log, right after that order's ORDER line:

    LOW_STOCK <sku> <units left after the order>

one line per SKU that crossed, sorted by SKU. A SKU that was already below the threshold before
the order gets no line, and rejected orders never get one. The report and the rest of the audit
log stay as they are."
"""

ORDERS = """id,customer,items,codes
D400,ann,KB-01x2;MS-03x1,
D401,ben,KB-01x1;KB-01x1;CB-02x16,
D402,cat,KB-01x5,
D403,dan,MS-03x3,SAVE10
D404,eve,BK-04x1,
D405,fay,ST-05x35;MS-03x1,
"""
STOCK = """sku,qty
KB-01,6
MS-03,8
CB-02,20
ST-05,40
BK-04,2
FS-00,100
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "crossing", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}, "env": {"SHOP_LOW_STOCK": "5"}},
    {"name": "default-threshold", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}},
    {"name": "threshold-zero", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}, "env": {"SHOP_LOW_STOCK": "0"}},
]

REF = {
    "drics": [
        ("shop.drc", """// The batch's audit lines: accepted and rejected orders, in the order they were read.
fn batch_events(orders: List<Order>, b: Batch) -> List<Str> {
    let mut out: List<Str> = []
    for o in orders {
        if let Some(r) = b.receipts.find(fn(r) { r.order_id == o.id }) {
            out.push(receipt_event(r))
        }""", """// The batch's audit lines: accepted and rejected orders, in the order they were read. After an
// accepted order, a LOW_STOCK line for each SKU it took from at or above `threshold` to below.
fn batch_events(orders: List<Order>, b: Batch, start: Map<Str, Int>, threshold: Int) -> List<Str> {
    let mut out: List<Str> = []
    let mut stock = start
    for o in orders {
        if let Some(r) = b.receipts.find(fn(r) { r.order_id == o.id }) {
            out.push(receipt_event(r))
            let before = stock
            for l in r.lines { stock[l.sku] = stock.get_or(l.sku, 0) - l.qty }
            for sku in stock {
                if before.get_or(sku, 0) >= threshold and stock[sku] < threshold {
                    out.push("LOW_STOCK ${sku} ${stock[sku]}")
                }
            }
        }"""),
        ("shop.drc", "    append_audit(cfg.audit_path, batch_events(orders, b))?",
         "    append_audit(cfg.audit_path, batch_events(orders, b, stock, cfg.low_stock))?"),
        ("shop.drc", "    expect batch_events(os, b) == [", "    expect batch_events(os, b, test_stock(), 0) == ["),
    ],
    "python": [
        ("shop/audit.py", '''def batch_events(orders: list[Order], b: Batch) -> list[str]:
    """The batch's audit lines: accepted and rejected orders, in the order they were read. Pure."""
    out: list[str] = []
    for o in orders:
        r = next((r for r in b.receipts if r.order_id == o.id), None)
        if r is not None:
            out.append(receipt_event(r))
            continue''', '''def batch_events(orders: list[Order], b: Batch, start: dict[str, int] | None = None,
                 threshold: int = 0) -> list[str]:
    """The batch's audit lines: accepted and rejected orders, in the order they were read. Pure.

    After an accepted order, a LOW_STOCK line for each SKU it took from at or above
    ``threshold`` to below it, sorted by SKU.
    """
    out: list[str] = []
    stock = dict(start or {})
    for o in orders:
        r = next((r for r in b.receipts if r.order_id == o.id), None)
        if r is not None:
            out.append(receipt_event(r))
            if start is None:
                continue
            before = dict(stock)
            for l in r.lines:
                stock[l.sku] = stock.get(l.sku, 0) - l.qty
            for sku in sorted(stock):
                if before.get(sku, 0) >= threshold and stock[sku] < threshold:
                    out.append(f"LOW_STOCK {sku} {stock[sku]}")
            continue'''),
        ("shop/app.py", "        append_audit(cfg.audit_path, batch_events(orders, b))",
         "        append_audit(cfg.audit_path, batch_events(orders, b, stock, cfg.low_stock))"),
    ],
}

# The obvious wrong way: write the alert where the stock is reduced.
TRAP = {
    "drics": [
        ("shop.drc", """    let mut out = stock
    out[sku] = have - qty
    Ok(out)""", """    let mut out = stock
    out[sku] = have - qty
    if have >= 3 and have - qty < 3 { append_audit("audit/audit.log", ["LOW_STOCK ${sku} ${have - qty}"])? }
    Ok(out)"""),
        ("shop.drc", "fn reserve(stock: Map<Str, Int>, sku: Str, qty: Int) -> Result<Map<Str, Int>, Str>\n",
         "fn reserve(stock: Map<Str, Int>, sku: Str, qty: Int) -> Result<Map<Str, Int>, Str> uses File\n"),
        ("shop.drc", "    -> Result<(Receipt, Map<Str, Int>), Str>\n{", "    -> Result<(Receipt, Map<Str, Int>), Str> uses File\n{"),
        ("shop.drc", "orders: List<Order>, tax_bps: Int) -> Batch {", "orders: List<Order>, tax_bps: Int) -> Batch uses File {"),
        ("shop.drc", 'test "stock and reservations" {', 'test "stock and reservations" uses File {'),
        ("shop.drc", 'test "placing an order" {', 'test "placing an order" uses File {'),
        ("shop.drc", 'test "a batch is all or nothing per order" {', 'test "a batch is all or nothing per order" uses File {'),
        ("shop.drc", 'test "report" {', 'test "report" uses File {'),
    ],
    "python": [
        ("shop/inventory.py", """    out[sku] = have - qty
    return out""", """    out[sku] = have - qty
    if have >= 3 > have - qty:
        from shop.audit import append_audit
        append_audit("audit/audit.log", [f"LOW_STOCK {sku} {have - qty}"])
    return out"""),
    ],
}

HIDDEN_DRICS = ""
HIDDEN_PY = ""
