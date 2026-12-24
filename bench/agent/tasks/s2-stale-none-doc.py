CATEGORY = "stale-doc"
TITLE = "Deliveries, next to a lookup whose comment wrongly says it returns None"

# find_product was refactored to index a map; its comment (Drics) and docstring (Python) still
# say "or None". Both signatures are honest (`-> Product`): Drics checks every caller against
# it, Python does not.

PROMPT = """\
Change request from the warehouse team:

"On days when goods arrive we now drop a delivery file, data/delivery.csv, in the same format as
data/stock.csv (`sku,qty`). Before the orders are processed, add the delivered units to the
stock. The file may be missing: then there was no delivery. A delivery line whose SKU is not in
the catalog is not added to the stock; list those lines at the end of the report, after
everything else, in a section

    Unknown deliveries:
      <sku>: <qty>

in file order (the section only appears when there are such lines). Everything else stays as it
is."
"""

SETUP = {
    "drics": [
        ("shop.drc", """// The product with this SKU, or None.
fn find_product(catalog: List<Product>, sku: Str) -> Option<Product> {
    catalog.find(fn(p) { p.sku == sku })
}""", """// The product with this SKU, or None.
fn find_product(catalog: List<Product>, sku: Str) -> Product {
    let mut by_sku: Map<Str, Product> = Map()
    for p in catalog { by_sku[p.sku] = p }
    by_sku[sku]
}"""),
        ("shop.drc", """        if find_product(out, f[0]).is_some() { return Err("catalog line ${n}: duplicate SKU ${f[0]}") }""",
         """        if out.any(fn(p) { p.sku == f[0] }) { return Err("catalog line ${n}: duplicate SKU ${f[0]}") }"""),
        ("shop.drc", """        let p = match find_product(catalog, item.sku) {
            Some(p) => p,
            None => return Err("unknown SKU ${item.sku}"),
        }""", """        if not catalog.any(fn(p) { p.sku == item.sku }) { return Err("unknown SKU ${item.sku}") }
        let p = find_product(catalog, item.sku)"""),
    ],
    "python": [
        ("shop/catalog.py", '''def find_product(catalog: list[Product], sku: str) -> Product | None:
    """The product with this SKU, or None. Pure."""
    for p in catalog:
        if p.sku == sku:
            return p
    return None''', '''def find_product(catalog: list[Product], sku: str) -> Product:
    """The product with this SKU, or None. Pure."""
    return {p.sku: p for p in catalog}[sku]'''),
        ("shop/catalog.py", """        if find_product(out, f[0]) is not None:""", """        if any(p.sku == f[0] for p in out):"""),
        ("shop/checkout.py", """        p = find_product(catalog, item.sku)
        if p is None:
            raise ValueError(f"unknown SKU {item.sku}")""", """        if not any(p.sku == item.sku for p in catalog):
            raise ValueError(f"unknown SKU {item.sku}")
        p = find_product(catalog, item.sku)"""),
    ],
}

REF = {
    "drics": [
        ("shop.drc", """// SKUs with fewer than `threshold` units, sorted by SKU.""", """// Add a delivery (stock.csv format) to the stock. Lines for SKUs that are not in the catalog
// are not added; they are returned, in file order.
fn apply_delivery(catalog: List<Product>, stock: Map<Str, Int>, text: Str)
    -> Result<(Map<Str, Int>, List<(Str, Int)>), Str>
{
    let mut out = stock
    let mut unknown: List<(Str, Int)> = []
    for entry in data_lines(text) {
        let (n, line) = entry
        let f = fields("delivery", n, line, 2)?
        let qty = match f[1].parse_int() {
            Ok(q) => q,
            Err(_) => return Err("delivery line ${n}: bad quantity '${f[1]}'"),
        }
        if catalog.any(fn(p) { p.sku == f[0] }) {
            out[f[0]] = out.get_or(f[0], 0) + qty
        } else {
            unknown.push((f[0], qty))
        }
    }
    Ok((out, unknown))
}

// SKUs with fewer than `threshold` units, sorted by SKU."""),
        ("shop.drc", """fn render_report(b: Batch, low_threshold: Int) -> Str {""", """fn render_report(b: Batch, low_threshold: Int, unknown: List<(Str, Int)>) -> Str {"""),
        ("shop.drc", """            out = out + "  ${sku}: ${n}\\n"
        }
    }
    out
}""", """            out = out + "  ${sku}: ${n}\\n"
        }
    }
    if not unknown.is_empty() {
        out = out + "Unknown deliveries:\\n"
        for u in unknown { out = out + "  ${u.0}: ${u.1}\\n" }
    }
    out
}"""),
        ("shop.drc", """    let stock = parse_stock(read_data(cfg, "stock.csv")?)?""", """    let snapshot = parse_stock(read_data(cfg, "stock.csv")?)?
    let delivery = read_file(cfg.data_dir + "/delivery.csv").unwrap_or("")
    let (stock, unknown) = apply_delivery(catalog, snapshot, delivery)?"""),
        ("shop.drc", """    print(render_report(b, cfg.low_stock))""", """    print(render_report(b, cfg.low_stock, unknown))"""),
        ("shop.drc", """    let text = render_report(b, 3)""", """    let text = render_report(b, 3, [])"""),
    ],
    "python": [
        ("shop/inventory.py", '''def low_stock(''', '''def apply_delivery(catalog_skus: set[str], stock: dict[str, int],
                   text: str) -> tuple[dict[str, int], list[tuple[str, int]]]:
    """Add a delivery (stock.csv format) to a copy of the stock. Pure; raises ValueError.

    Lines for SKUs not in ``catalog_skus`` are not added; they are returned, in file order.
    """
    out = dict(stock)
    unknown: list[tuple[str, int]] = []
    for n, line in data_lines(text):
        f = fields("delivery", n, line, 2)
        qty = parse_int(f[1])
        if qty is None:
            raise ValueError(f"delivery line {n}: bad quantity '{f[1]}'")
        if f[0] in catalog_skus:
            out[f[0]] = out.get(f[0], 0) + qty
        else:
            unknown.append((f[0], qty))
    return out, unknown


def low_stock('''),
        ("shop/report.py", '''def render_report(b: Batch, low_threshold: int) -> str:''',
         '''def render_report(b: Batch, low_threshold: int, unknown: list[tuple[str, int]] | None = None) -> str:'''),
        ("shop/report.py", """        for sku, n in low:
            out += f"  {sku}: {n}\\n"
    return out""", """        for sku, n in low:
            out += f"  {sku}: {n}\\n"
    if unknown:
        out += "Unknown deliveries:\\n"
        for sku, n in unknown:
            out += f"  {sku}: {n}\\n"
    return out"""),
        ("shop/app.py", "from shop.inventory import parse_stock", "from shop.inventory import apply_delivery, parse_stock"),
        ("shop/app.py", """        stock = parse_stock(read_data(cfg, "stock.csv"))""", """        stock = parse_stock(read_data(cfg, "stock.csv"))
        try:
            delivery = read_data(cfg, "delivery.csv")
        except ValueError:
            delivery = ""
        stock, unknown = apply_delivery({p.sku for p in catalog}, stock, delivery)"""),
        ("shop/app.py", """    print(render_report(b, cfg.low_stock))""", """    print(render_report(b, cfg.low_stock, unknown))"""),
    ],
}

# Trusting the docstring: test the lookup for None.
TRAP = {
    "drics": [],
    "python": [e for e in REF["python"] if e[0] != "shop/app.py"] + [
        ("shop/app.py", """        stock = parse_stock(read_data(cfg, "stock.csv"))""", """        stock = parse_stock(read_data(cfg, "stock.csv"))
        try:
            delivery = read_data(cfg, "delivery.csv")
        except ValueError:
            delivery = ""
        from shop.catalog import find_product
        unknown = []
        for sku, qty in parse_stock(delivery).items():
            if find_product(catalog, sku) is None:
                unknown.append((sku, qty))
            else:
                stock[sku] = stock.get(sku, 0) + qty"""),
        ("shop/app.py", """    print(render_report(b, cfg.low_stock))""", """    print(render_report(b, cfg.low_stock, unknown))"""),
    ],
}
del TRAP["drics"]

DELIVERY = """sku,qty
BK-04,5
XX-77,3
KB-01,2
FS-00,10
YY-01,1
"""
ORDERS = """id,customer,items,codes
N100,ann,BK-04x4,
N101,ben,KB-01x6,
N102,cat,ZZ-01x1,
N103,dan,FS-00x1;MS-03x1,
"""
STOCK_NO_FS = """sku,qty
KB-01,5
MS-03,8
CB-02,20
ST-05,40
BK-04,2
"""

SCENARIOS = [
    {"name": "sample-no-delivery"},
    {"name": "delivery", "data": {"delivery.csv": DELIVERY, "orders.csv": ORDERS}},
    {"name": "delivery-new-sku", "data": {"delivery.csv": DELIVERY, "orders.csv": ORDERS, "stock.csv": STOCK_NO_FS}},
    {"name": "delivery-all-known", "data": {"delivery.csv": "sku,qty\nBK-04,1\n"}},
    {"name": "no-delivery-orders", "data": {"orders.csv": ORDERS}},
]

HIDDEN_DRICS = ""
HIDDEN_PY = ""
