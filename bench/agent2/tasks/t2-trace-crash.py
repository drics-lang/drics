import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from _incident import INCIDENT_TEXT  # noqa: E402

CATEGORY = "control"
CROSSING = False
TITLE = "One bad order line stopped the job (from a recorded run)"

PROMPT = """\
Incident report from Operations:

"Last night's job stopped before doing anything: no audit lines, no report, none of the day's
orders booked."

The production run was recorded. {incident}

Find the cause and fix it so that one bad order line can never stop the job again. An order line
that cannot be parsed (a bad item, an unknown shipping method, the wrong number of fields) is
rejected on its own, with the parse error as its reason (for example `order B205: bad item ""`).
Its order id is the line's first field, trimmed. It gets a REJECT audit line and is listed under
Rejected orders like any other rejected order, at its place in file order, and the other orders are
processed as usual. A duplicate order id and errors in the other data files still stop the job.
Add a test that would have caught it.
"""
PROMPT_VARS = {lang: {"incident": t} for lang, t in INCIDENT_TEXT.items()}

PROD = """id,customer,items,codes,ship
B200,ann,KB-01x1;MS-03x1,SAVE10,standard
B201,ben,CB-02x3,,standard
B205,cat,ST-05x2;,,standard
B206,dan,BK-07x1,TENOFF,pickup
"""
INCIDENT = {"data": {"orders.csv": PROD}, "env": {"SHOP_RUN": "2026-12-22"}}

MORE = """id,customer,items,codes,ship
M1,ann,KB-01x1,,drone
M2,ben,MS-03x2,,standard
 M3 ,cat,ST-05x0,,standard
M4,dan,KB-01x2;ZZ-99x1,,standard
M5,eve,CB-02x1
M6,fay,BK-07x1,,pickup,extra
M7,cat,x3,,standard
M8,ann,CB-02x2,,express
"""

SCENARIOS = [
    {"name": "production", **INCIDENT},
    {"name": "many", "data": {"orders.csv": MORE}, "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "sample"},
    {"name": "duplicate", "data": {"orders.csv": "id,customer,items,codes,ship\nQ1,ann,KB-01x1,,standard\nQ1,ben,KB-01x1,,standard\n"}},
    {"name": "bad-catalog", "data": {"orders.csv": PROD, "catalog.csv": "sku,name,category,price,weight_g,tax_class\nKB-01,Keyboard,hardware,49.99,900,std\n"}},
]

REF = {
    "python": [
        ("shop/orders.py", '''def merge_lines(lines) -> tuple:''', '''def parse_order_lines(src: str) -> list:
    """orders.csv as a list, in file order, of Orders and of Rejects for the lines that cannot be
    parsed (the id is the line's first field). Raises DataError on a duplicate id."""
    out = []
    seen = set()
    for line in text.data_lines(src):
        oid = line.split(",")[0].strip()
        try:
            entry = parse_order(line)
        except DataError as e:
            entry = Reject(oid, str(e))
        if oid in seen:
            raise DataError(f"orders: duplicate id {oid}")
        seen.add(oid)
        out.append(entry)
    return out


def merge_lines(lines) -> tuple:'''),
        ("shop/orders.py", "from shop.model import DataError, Line, Order", "from shop.model import DataError, Line, Order, Reject"),
        ("tests/test_app.py", '''        with open("data/orders.csv", "a") as f:
            f.write("X1,ann,KB-01x,,standard\\n")''', '''        with open("data/catalog.csv", "a") as f:
            f.write("X1,Bad,hardware,1.5,1,std\\n")'''),
        ("shop/app.py", '''    return (ctx, inventory.parse_stock(src["stock.csv"]), orders.parse_orders(src["orders.csv"]),''',
         '''    return (ctx, inventory.parse_stock(src["stock.csv"]), orders.parse_order_lines(src["orders.csv"]),'''),
        ("shop/app.py", '''    for order in todo:
        try:''', '''    for order in todo:
        if isinstance(order, Reject):
            rejects.append(order)
            journal.write_lines(cfg.audit_path, [checkout.reject_event(order)])
            continue
        try:'''),
    ],
    "drics": [
        ("shop/orders.drc", '''// Lines with the same sku added up, in the order each sku first appears.''', '''// orders.csv as a list, in file order, of Orders and of Rejects for the lines that cannot be
// parsed (the id is the line's first field). Fails on a duplicate id.
pub fn parse_order_lines(src: Str) -> Result<List<Result<model.Order, model.Reject>>, Str> {
    let mut out = []
    let mut seen = Map()
    for line in text.data_lines(src) {
        let id = line.split(",")[0].trim()
        let entry = match parse_order(line) {
            Ok(o) => Ok(o),
            Err(e) => Err(model.Reject { order_id: id, reason: e }),
        }
        if seen.contains(id) {
            return Err("orders: duplicate id ${id}")
        }
        seen[id] = true
        out.push(entry)
    }
    Ok(out)
}

// Lines with the same sku added up, in the order each sku first appears.'''),
        ("shop/app.drc", '''    orders: List<model.Order>
''', '''    orders: List<Result<model.Order, model.Reject>>
'''),
        ("shop/app.drc", '''        orders: orders.parse_orders(orders_src)?,''', '''        orders: orders.parse_order_lines(orders_src)?,'''),
        ("shop/app.drc", '''    for order in data.orders {
        match checkout.place(ctx, order, stock) {''', '''    for entry in data.orders {
        let order = match entry {
            Ok(o) => o,
            Err(bad) => {
                rejects.push(bad)
                journal.write_lines(cfg.audit_path, [checkout.reject_event(bad)])?
                continue
            },
        }
        match checkout.place(ctx, order, stock) {'''),
    ],
}
