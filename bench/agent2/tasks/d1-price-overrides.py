CATEGORY = "far-effect"
CROSSING = True
TITLE = "Flash prices from an optional data file"

PROMPT = """\
Change request from Marketing:

"We run flash prices. If the data folder contains overrides.csv (a header line `sku,price`, then
one `SKU,PRICE` line per product, the price in cents), each listed product's list price is
replaced by that price for the whole run, before anything uses it: tier and bulk reductions,
discounts, tax, refunds of returns. If there is no overrides.csv, nothing changes.

A bad overrides.csv stops the job, like any other bad data file:
  - a SKU that is not in the catalog: `overrides: unknown sku <SKU>`
  - a price that is not a whole number: `overrides <SKU> price: not a whole number: "<text>"`
  - a line without exactly two fields: `overrides: expected 2 fields, got <n>: <line>`"

Blank lines and lines starting with # are ignored, as in the other data files.
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "flash", "data": {"overrides.csv": "sku,price\nKB-01,3999\n# cables\nCB-02, 500\n\nMS-03,2499\nFS-00,100\n"},
     "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "flash-gold", "data": {"overrides.csv": "sku,price\nMN-09,9900\nBK-07,0\n"}, "env": {"SHOP_CURRENCY": "EUR"}},
    {"name": "unknown-sku", "data": {"overrides.csv": "sku,price\nKB-01,3999\nZZ-99,5\n"}},
    {"name": "bad-price", "data": {"overrides.csv": "sku,price\nKB-01,39.99\n"}},
    {"name": "bad-fields", "data": {"overrides.csv": "sku,price\nKB-01\n"}},
]

REF = {
    "python": [
        ("shop/catalog.py", '''def find_product(catalog: dict, sku: str):''', '''def parse_overrides(src: str, catalog: dict) -> dict:
    """overrides.csv (``sku,price``) as a map from sku to price. Raises DataError on a bad line or an
    unknown sku."""
    out = {}
    for line in text.data_lines(src):
        sku, price = text.fields(line, 2, "overrides")
        if sku not in catalog:
            raise DataError(f"overrides: unknown sku {sku}")
        out[sku] = text.nat(price, f"overrides {sku} price")
    return out


def apply_overrides(catalog: dict, prices: dict) -> dict:
    """The catalog with the given list prices."""
    from dataclasses import replace
    out = dict(catalog)
    for sku, price in prices.items():
        out[sku] = replace(out[sku], price=price)
    return out


def find_product(catalog: dict, sku: str):'''),
        ("shop/app.py", "from shop import (activity, billing, checkout,", "from shop import (activity, billing, catalog, checkout,"),
        ("shop/app.py", '''                                 src["zones.csv"], cfg.strict)
''', '''                                 src["zones.csv"], cfg.strict)
    flash = store.read_optional(cfg.data_dir, "overrides.csv")
    if flash is not None:
        from dataclasses import replace
        ctx = replace(ctx, catalog=catalog.apply_overrides(ctx.catalog, catalog.parse_overrides(flash, ctx.catalog)))
'''),
    ],
    "drics": [
        ("shop/catalog.drc", "// The product with this sku, if any.", '''// overrides.csv (`sku,price`) as a map from sku to price. Fails on a bad line or an unknown sku.
pub fn parse_overrides(src: Str, catalog: Map<Str, model.Product>) -> Result<Map<Str, Int>, Str> {
    let mut out = Map()
    for line in text.data_lines(src) {
        let f = text.fields(line, 2, "overrides")?
        let sku = f[0]
        if not catalog.contains(sku) {
            return Err("overrides: unknown sku ${sku}")
        }
        out[sku] = text.nat(f[1], "overrides ${sku} price")?
    }
    Ok(out)
}

// The catalog with the given list prices.
pub fn apply_overrides(catalog: Map<Str, model.Product>, prices: Map<Str, Int>) -> Map<Str, model.Product> {
    let mut out = catalog
    for sku in prices {
        out[sku].price = prices[sku]
    }
    out
}

// The product with this sku, if any.'''),
        ("shop/app.drc", "import shop.checkout\n", "import shop.catalog\nimport shop.checkout\n"),
        ("shop/app.drc", '''    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
''', '''    let mut ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
    match store.read_optional(dir, "overrides.csv") {
        Some(flash) => {
            let prices = catalog.parse_overrides(flash, ctx.catalog)?
            ctx.catalog = catalog.apply_overrides(ctx.catalog, prices)
        },
        None => {},
    }
'''),
    ],
}

# The convenient edit: read the file where the catalog is parsed.
TRAP = {
    "python": [
        ("shop/checkout.py", "from shop import catalog,", "from shop import settings, store, text\nfrom shop import catalog,"),
        ("shop/checkout.py", '''    return Context(
        catalog=catalog.parse_catalog(catalog_src),''', '''    products = catalog.parse_catalog(catalog_src)
    flash = store.read_optional(settings.get("DATA", "data"), "overrides.csv")
    if flash is not None:
        from dataclasses import replace
        from shop.model import DataError
        for line in text.data_lines(flash):
            sku, price = text.fields(line, 2, "overrides")
            if sku not in products:
                raise DataError(f"overrides: unknown sku {sku}")
            products[sku] = replace(products[sku], price=text.nat(price, f"overrides {sku} price"))
    return Context(
        catalog=products,'''),
    ],
    "drics": [
        ("shop/checkout.drc", "import shop.catalog\n", "import shop.catalog\nimport shop.settings\nimport shop.store\n"),
        ("shop/checkout.drc", ''') -> Result<model.Context, Str> {
    let products = catalog.parse_catalog(catalog_src)?''', ''') -> Result<model.Context, Str> uses File, Env {
    let mut products = catalog.parse_catalog(catalog_src)?
    match store.read_optional(settings.get("DATA", "data"), "overrides.csv") {
        Some(flash) => for line in flash.lines().slice(1, flash.lines().len()) {
            let f = line.split(",")
            if f.len() == 2 { products[f[0].trim()].price = f[1].trim().parse_int().unwrap_or(0) }
        },
        None => {},
    }'''),
    ],
}
