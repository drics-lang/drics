CATEGORY = "config"
CROSSING = True
TITLE = "Configurable free-shipping threshold"

PROMPT = """\
Change request from Sales:

"Make the free-shipping threshold a setting: SHOP_FREE_SHIPPING, in cents. When it is not set, the
threshold stays 10000 (100.00), as now. `0` turns free shipping by amount off (the SHIPFREE code
still gives free standard shipping). A value that is not a whole number stops the job with the
error `SHOP_FREE_SHIPPING must be a whole number, got <value>`."
"""

ORDERS = """id,customer,items,codes,ship
E400,cat,MS-03x2,,standard
E401,ben,MN-09x1,,standard
E402,dan,ST-05x3,SHIPFREE,standard
E403,ann,KB-01x3,SAVE10,standard
E404,cat,KB-01x1,,express
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "lower", "env": {"SHOP_FREE_SHIPPING": "5000"}, "data": {"orders.csv": ORDERS},
     "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "off", "env": {"SHOP_FREE_SHIPPING": "0"}, "data": {"orders.csv": ORDERS}},
    {"name": "higher", "env": {"SHOP_FREE_SHIPPING": "20000"}},
    {"name": "sample-off", "env": {"SHOP_FREE_SHIPPING": "0"}},
    {"name": "bad", "env": {"SHOP_FREE_SHIPPING": "50.00"}},
]

REF = {
    "python": [
        ("shop/model.py", '''    strict: bool        # reject orders with unknown discount codes (else ignore the code)
''', '''    strict: bool        # reject orders with unknown discount codes (else ignore the code)
    free_from: int = 10000   # goods from this many cents ship free (0: never by amount)
'''),
        ("shop/checkout.py", '''                  strict: bool) -> Context:''', '''                  strict: bool, free_from: int = 10000) -> Context:'''),
        ("shop/checkout.py", '''        strict=strict,
    )''', '''        strict=strict,
        free_from=free_from,
    )'''),
        ("shop/checkout.py", '''    ship = shipping.cost(zone, pricing.total_weight(priced), order.ship, sub - off,
                         discounts.free_shipping(order.codes))''', '''    ship = shipping.cost_from(zone, pricing.total_weight(priced), order.ship, sub - off,
                              discounts.free_shipping(order.codes), ctx.free_from)'''),
        ("shop/shipping.py", '''def cost(zone: Zone, weight_g: int, method: str, goods: int, free_code: bool) -> int:
    """The shipping cost of an order."""
    if method == "pickup":''', '''def cost(zone: Zone, weight_g: int, method: str, goods: int, free_code: bool) -> int:
    """The shipping cost of an order, with the standard threshold."""
    return cost_from(zone, weight_g, method, goods, free_code, free_threshold())


def cost_from(zone: Zone, weight_g: int, method: str, goods: int, free_code: bool, free_from: int) -> int:
    """The shipping cost of an order when goods from ``free_from`` ship free (0: never)."""
    if method == "pickup":'''),
        ("shop/shipping.py", '''    if free_code or goods >= free_threshold():
        return 0''', '''    if free_code or (free_from > 0 and goods >= free_from):
        return 0'''),
        ("shop/app.py", "from shop import (activity, billing, checkout,", "from shop import (activity, billing, checkout, shipping,"),
        ("shop/app.py", '''                                 src["zones.csv"], cfg.strict)
''', '''                                 src["zones.csv"], cfg.strict,
                                 settings.get_int("FREE_SHIPPING", shipping.free_threshold()))
'''),
    ],
    "drics": [
        ("shop/model.drc", '''    strict: Bool // reject orders with unknown discount codes (else ignore the code)
''', '''    strict: Bool // reject orders with unknown discount codes (else ignore the code)
    free_from: Int // goods from this many cents ship free (0: never by amount)
'''),
        ("shop/checkout.drc", '''    strict: Bool,
) -> Result<model.Context, Str> {''', '''    strict: Bool,
    free_from: Int,
) -> Result<model.Context, Str> {'''),
        ("shop/checkout.drc", "Ok(model.Context { catalog: products, customers, rates, zones, strict })",
         "Ok(model.Context { catalog: products, customers, rates, zones, strict, free_from })"),
        ("shop/checkout.drc", '''    let ship = shipping.cost(
        zone,''', '''    let ship = shipping.cost_from(
        zone,'''),
        ("shop/checkout.drc", '''        discounts.free_shipping(order.codes),
    )''', '''        discounts.free_shipping(order.codes),
        ctx.free_from,
    )'''),
        ("shop/shipping.drc", '''// The shipping cost of an order.
pub fn cost(zone: model.Zone, weight_g: Int, method: Str, goods: Int, free_code: Bool) -> Int
    requires weight_g >= 0
{''', '''// The shipping cost of an order, with the standard threshold.
pub fn cost(zone: model.Zone, weight_g: Int, method: Str, goods: Int, free_code: Bool) -> Int
    requires weight_g >= 0
{
    cost_from(zone, weight_g, method, goods, free_code, free_threshold())
}

// The shipping cost of an order when goods from `free_from` ship free (0: never).
pub fn cost_from(zone: model.Zone, weight_g: Int, method: Str, goods: Int, free_code: Bool, free_from: Int) -> Int
    requires weight_g >= 0
{'''),
        ("shop/shipping.drc", "    if free_code or goods >= free_threshold() { 0 } else { std }",
         "    if free_code or (free_from > 0 and goods >= free_from) { 0 } else { std }"),
        ("shop/app.drc", "import shop.settings\n", "import shop.settings\nimport shop.shipping\n"),
        ("shop/app.drc", "fn load(cfg: config.Config) -> Result<Loaded, Str> uses File {", "fn load(cfg: config.Config) -> Result<Loaded, Str> uses File, Env {"),
        ("shop/app.drc", '''    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
''', '''    let free_from = settings.get_int("FREE_SHIPPING", shipping.free_threshold())?
    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict, free_from)?
'''),
        ("shop/suite.drc", "match checkout.build_context(catalog_csv(), customers_csv(), rates_csv(), zones_csv(), strict) {",
         "match checkout.build_context(catalog_csv(), customers_csv(), rates_csv(), zones_csv(), strict, 10000) {"),
        ("shop/suite.drc", '''            zones: Map(),
            strict,
        },''', '''            zones: Map(),
            strict,
            free_from: 10000,
        },'''),
    ],
}

# The convenient edit: read the setting where the threshold is defined.
TRAP = {
    "python": [
        ("shop/shipping.py", "from shop import text\n", "from shop import settings, text\n"),
        ("shop/shipping.py", '''    return 10000
''', '''    return settings.get_int("FREE_SHIPPING", 10000)
'''),
        ("shop/shipping.py", '''    if free_code or goods >= free_threshold():
        return 0''', '''    threshold = free_threshold()
    if free_code or (threshold > 0 and goods >= threshold):
        return 0'''),
    ],
    "drics": [
        ("shop/shipping.drc", "import shop.text\n", "import shop.settings\nimport shop.text\n"),
        ("shop/shipping.drc", '''pub fn free_threshold() -> Int {
    10000
}''', '''pub fn free_threshold() -> Int uses Env {
    settings.get_int("FREE_SHIPPING", 10000).unwrap_or(10000)
}'''),
    ],
}
