CATEGORY = "far-effect"
TITLE = "Tax-exempt categories from a new setting"

PROMPT = """\
Change request from Accounting:

"Some product categories are tax-exempt in some states. Add a setting, the environment variable
SHOP_TAX_EXEMPT: a comma-separated list of category names. Compare names case-insensitively
and ignore spaces around them; unset or empty means no category is exempt.

Lines whose product is in an exempt category are not taxed. Discounts reduce the taxable amount
first, so an order's tax becomes

    tax = (max(0, taxable - discount) * rate), rounded half up to a cent as today

where taxable is the sum of the line totals of the order's non-exempt lines and discount is the
order's whole discount. Totals are still subtotal - discount + tax. Nothing else changes."
"""

ORDERS = """id,customer,items,codes
C300,ann,BK-04x1;ST-05x1,TENOFF
C301,ben,KB-01x1;BK-04x1,SAVE10
C302,cat,FS-00x3;CB-02x2,
C303,dan,BK-04x1,
C304,eve,MS-03x1;ST-05x4,STICKERS
"""
STOCK = """sku,qty
KB-01,5
MS-03,8
CB-02,20
ST-05,40
BK-04,9
FS-00,100
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "unset", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}},
    {"name": "books-promo", "data": {"orders.csv": ORDERS, "stock.csv": STOCK},
     "env": {"SHOP_TAX_EXEMPT": " Books , PROMO"}},
    {"name": "hardware", "data": {"orders.csv": ORDERS, "stock.csv": STOCK},
     "env": {"SHOP_TAX_EXEMPT": "hardware", "SHOP_TAX_BPS": "1000"}},
    {"name": "empty", "data": {"orders.csv": ORDERS, "stock.csv": STOCK}, "env": {"SHOP_TAX_EXEMPT": ""}},
    {"name": "sample-books", "env": {"SHOP_TAX_EXEMPT": "books,accessories"}},
]

REF = {
    "drics": [
        ("shop.drc", """    low_stock: Int      // SHOP_LOW_STOCK, report SKUs with fewer units than this, default 3
}""", """    low_stock: Int      // SHOP_LOW_STOCK, report SKUs with fewer units than this, default 3
    tax_exempt: List<Str>   // SHOP_TAX_EXEMPT, lower-case category names, default none
}"""),
        ("shop.drc", """    Config { data_dir: "data", audit_path: "audit/audit.log", tax_bps: 800, low_stock: 3 }
}""", """    Config { data_dir: "data", audit_path: "audit/audit.log", tax_bps: 800, low_stock: 3, tax_exempt: [] }
}

// SHOP_TAX_EXEMPT: comma-separated categories, lower-cased; blanks are dropped.
fn parse_exempt(text: Option<Str>) -> List<Str> {
    match text {
        Some(t) => t.split(",").map(fn(c) { c.trim().lower() }).filter(fn(c) { not c.is_empty() }),
        None => [],
    }
}"""),
        ("shop.drc", """fn load_config() -> Result<Config, Str> uses Env {
    config_from(env_var("SHOP_DATA_DIR"), env_var("SHOP_AUDIT_PATH"), env_var("SHOP_TAX_BPS"),
                env_var("SHOP_LOW_STOCK"))
}""", """fn load_config() -> Result<Config, Str> uses Env {
    let mut cfg = config_from(env_var("SHOP_DATA_DIR"), env_var("SHOP_AUDIT_PATH"), env_var("SHOP_TAX_BPS"),
                              env_var("SHOP_LOW_STOCK"))?
    cfg.tax_exempt = parse_exempt(env_var("SHOP_TAX_EXEMPT"))
    Ok(cfg)
}"""),
        ("shop.drc", """fn place_order(catalog: List<Product>, stock: Map<Str, Int>, order: Order, tax_bps: Int)
    -> Result<(Receipt, Map<Str, Int>), Str>
{""", """fn place_order(catalog: List<Product>, stock: Map<Str, Int>, order: Order, tax_bps: Int,
               exempt: List<Str>) -> Result<(Receipt, Map<Str, Int>), Str>
{"""),
        ("shop.drc", """    let t = tax(sub - off, tax_bps)""", """    let taxable = lines.filter(fn(l) { not exempt.contains(l.category.lower()) }).fold(0, fn(acc, l) { acc + l.total })
    let t = tax(max(0, taxable - off), tax_bps)"""),
        ("shop.drc", """fn process_orders(catalog: List<Product>, stock: Map<Str, Int>, orders: List<Order>, tax_bps: Int) -> Batch {""",
         """fn process_orders(catalog: List<Product>, stock: Map<Str, Int>, orders: List<Order>, tax_bps: Int,
                  exempt: List<Str>) -> Batch {"""),
        ("shop.drc", "        match place_order(catalog, b.stock, o, tax_bps) {", "        match place_order(catalog, b.stock, o, tax_bps, exempt) {"),
        ("shop.drc", "    let b = process_orders(catalog, stock, orders, cfg.tax_bps)", "    let b = process_orders(catalog, stock, orders, cfg.tax_bps, cfg.tax_exempt)"),
        ("shop.drc", """order("A1", "KB-01x1;CB-02x3", "SAVE10"), 800)?""", """order("A1", "KB-01x1;CB-02x3", "SAVE10"), 800, [])?"""),
        ("shop.drc", """order("A2", "BK-04x3", ""), 800)""", """order("A2", "BK-04x3", ""), 800, [])"""),
        ("shop.drc", """order("A3", "ZZ-01x1", ""), 800)""", """order("A3", "ZZ-01x1", ""), 800, [])"""),
        ("shop.drc", """    let os = [order("A1", "BK-04x1", ""), order("A2", "KB-01x1;BK-04x5", ""), order("A3", "BK-04x1", "")]
    let b = process_orders(test_catalog(), test_stock(), os, 800)""", """    let os = [order("A1", "BK-04x1", ""), order("A2", "KB-01x1;BK-04x5", ""), order("A3", "BK-04x1", "")]
    let b = process_orders(test_catalog(), test_stock(), os, 800, [])"""),
        ("shop.drc", """    let os = [order("A1", "KB-01x1;CB-02x3", "SAVE10"), order("A2", "BK-04x9", "")]
    let b = process_orders(test_catalog(), test_stock(), os, 800)""", """    let os = [order("A1", "KB-01x1;CB-02x3", "SAVE10"), order("A2", "BK-04x9", "")]
    let b = process_orders(test_catalog(), test_stock(), os, 800, [])"""),
    ],
    "python": [
        ("shop/config.py", """    low_stock: int = 3                      # SHOP_LOW_STOCK, report SKUs with fewer units than this
""", """    low_stock: int = 3                      # SHOP_LOW_STOCK, report SKUs with fewer units than this
    tax_exempt: tuple[str, ...] = ()        # SHOP_TAX_EXEMPT, lower-case category names
"""),
        ("shop/config.py", '''def load_config() -> Config:''', '''def parse_exempt(text: str | None) -> tuple[str, ...]:
    """SHOP_TAX_EXEMPT: comma-separated categories, lower-cased; blanks are dropped. Pure."""
    if text is None:
        return ()
    return tuple(c.strip().lower() for c in text.split(",") if c.strip())


def load_config() -> Config:'''),
        ("shop/config.py", """    return config_from(env.get("SHOP_DATA_DIR"), env.get("SHOP_AUDIT_PATH"),
                       env.get("SHOP_TAX_BPS"), env.get("SHOP_LOW_STOCK"))""", """    cfg = config_from(env.get("SHOP_DATA_DIR"), env.get("SHOP_AUDIT_PATH"),
                      env.get("SHOP_TAX_BPS"), env.get("SHOP_LOW_STOCK"))
    return replace(cfg, tax_exempt=parse_exempt(env.get("SHOP_TAX_EXEMPT")))"""),
        ("shop/checkout.py", """                tax_bps: int) -> tuple[Receipt, dict[str, int]]:""", """                tax_bps: int, exempt: tuple[str, ...] = ()) -> tuple[Receipt, dict[str, int]]:"""),
        ("shop/checkout.py", """    t = tax(sub - off, tax_bps)""", """    taxable = sum(l.total for l in lines if l.category.lower() not in exempt)
    t = tax(max(0, taxable - off), tax_bps)"""),
        ("shop/checkout.py", """                   tax_bps: int) -> Batch:""", """                   tax_bps: int, exempt: tuple[str, ...] = ()) -> Batch:"""),
        ("shop/checkout.py", "            r, left = place_order(catalog, b.stock, o, tax_bps)", "            r, left = place_order(catalog, b.stock, o, tax_bps, exempt)"),
        ("shop/app.py", "        b = process_orders(catalog, stock, orders, cfg.tax_bps)", "        b = process_orders(catalog, stock, orders, cfg.tax_bps, cfg.tax_exempt)"),
    ],
}

# The obvious wrong way: read the variable where the tax is computed.
TRAP = {
    "drics": [e for e in REF["drics"] if e[1].startswith(("fn place_order", "    let t = tax", "fn process_orders",
                                                           "        match place_order", "    let b = process"))
              or "800" in e[1]],
    "python": [
        ("shop/checkout.py", """    t = tax(sub - off, tax_bps)""", """    import os
    exempt = [c.strip().lower() for c in os.environ.get("SHOP_TAX_EXEMPT", "").split(",") if c.strip()]
    taxable = sum(l.total for l in lines if l.category.lower() not in exempt)
    t = tax(max(0, taxable - off), tax_bps)"""),
    ],
}
TRAP["drics"] = [
    ("shop.drc", """    let t = tax(sub - off, tax_bps)""", """    let exempt = env_var("SHOP_TAX_EXEMPT").unwrap_or("").split(",").map(fn(c) { c.trim().lower() })
    let taxable = lines.filter(fn(l) { not exempt.contains(l.category.lower()) }).fold(0, fn(acc, l) { acc + l.total })
    let t = tax(max(0, taxable - off), tax_bps)"""),
    ("shop.drc", "    -> Result<(Receipt, Map<Str, Int>), Str>\n{", "    -> Result<(Receipt, Map<Str, Int>), Str> uses Env\n{"),
    ("shop.drc", "orders: List<Order>, tax_bps: Int) -> Batch {", "orders: List<Order>, tax_bps: Int) -> Batch uses Env {"),
    ("shop.drc", 'test "placing an order" {', 'test "placing an order" uses Env {'),
    ("shop.drc", 'test "a batch is all or nothing per order" {', 'test "a batch is all or nothing per order" uses Env {'),
    ("shop.drc", 'test "report" {', 'test "report" uses Env {'),
]

HIDDEN_DRICS = ""
HIDDEN_PY = ""
