CATEGORY = "config"
CROSSING = True
TITLE = "Configurable tax rounding"

PROMPT = """\
Change request from Tax:

"Some tax authorities want tax rounded down to the cent, not half up. Add the setting
SHOP_TAX_ROUNDING: `half_up` (the default, as now) or `down`. With `down`, the tax of each tax
class and the tax on shipping are rounded down instead of half up; prices, discounts and everything
else are rounded as before. Any other value stops the job with the error
`SHOP_TAX_ROUNDING must be half_up or down, got <value>`."
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "down", "env": {"SHOP_TAX_ROUNDING": "down"}, "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "half-up", "env": {"SHOP_TAX_ROUNDING": "half_up", "SHOP_STRICT": "1"}},
    {"name": "down-strict", "env": {"SHOP_TAX_ROUNDING": "down", "SHOP_STRICT": "1", "SHOP_CURRENCY": "CAD"}},
    {"name": "bad", "env": {"SHOP_TAX_ROUNDING": "floor"}},
]

REF = {
    "python": [
        ("shop/config.py", '''    title: str
''', '''    title: str
    tax_round_down: bool = False
'''),
        ("shop/config.py", '''def load() -> Config:''', '''def parse_rounding(v: str) -> bool:
    """``half_up`` or ``down``: whether tax is rounded down. Raises DataError otherwise."""
    if v not in ("half_up", "down"):
        raise DataError(f"SHOP_TAX_ROUNDING must be half_up or down, got {v}")
    return v == "down"


def load() -> Config:'''),
        ("shop/config.py", '''        title=or_default("TITLE", "Nightly report"),
    )''', '''        title=or_default("TITLE", "Nightly report"),
        tax_round_down=parse_rounding(or_default("TAX_ROUNDING", "half_up")),
    )'''),
        ("shop/model.py", '''    strict: bool        # reject orders with unknown discount codes (else ignore the code)
''', '''    strict: bool        # reject orders with unknown discount codes (else ignore the code)
    tax_round_down: bool = False   # round tax down instead of half up
'''),
        ("shop/checkout.py", '''                  strict: bool) -> Context:''', '''                  strict: bool, tax_round_down: bool = False) -> Context:'''),
        ("shop/checkout.py", '''        strict=strict,
    )''', '''        strict=strict,
        tax_round_down=tax_round_down,
    )'''),
        ("shop/checkout.py", "    t = tax.order_tax(ctx.rates, cust, priced, off, ship)",
         "    t = tax.order_tax(ctx.rates, cust, priced, off, ship, ctx.tax_round_down)"),
        ("shop/tax.py", '''def class_tax(gross: int, share: int, bps: int) -> int:
    """The tax of one class: its gross less its share of the discount, never below zero."""
    return money.bps_of(max(0, gross - share), bps)


def order_tax(rates, customer: Customer, lines, discount: int, shipping: int) -> int:''', '''def round_tax(amount: int, bps: int, down: bool) -> int:
    """The tax at ``bps`` on ``amount``, rounded down or half up."""
    return amount * bps // 10000 if down else money.bps_of(amount, bps)


def class_tax(gross: int, share: int, bps: int, down: bool = False) -> int:
    """The tax of one class: its gross less its share of the discount, never below zero."""
    return round_tax(max(0, gross - share), bps, down)


def order_tax(rates, customer: Customer, lines, discount: int, shipping: int, down: bool = False) -> int:'''),
        ("shop/tax.py", '''        tax += class_tax(totals[cls], shares[cls], rate_for(rates, customer.region, cls))
    tax += money.bps_of(shipping, rate_for(rates, customer.region, "ship"))''', '''        tax += class_tax(totals[cls], shares[cls], rate_for(rates, customer.region, cls), down)
    tax += round_tax(shipping, rate_for(rates, customer.region, "ship"), down)'''),
        ("shop/app.py", '''                                 src["zones.csv"], cfg.strict)
''', '''                                 src["zones.csv"], cfg.strict, cfg.tax_round_down)
'''),
    ],
    "drics": [
        ("shop/config.drc", '''    title: Str
}''', '''    title: Str
    tax_round_down: Bool
}'''),
        ("shop/config.drc", '''// The settings of this run. Fails on a bad value.''', '''// `half_up` or `down`: whether tax is rounded down.
pub fn parse_rounding(v: Str) -> Result<Bool, Str> {
    if v != "half_up" and v != "down" {
        return Err("SHOP_TAX_ROUNDING must be half_up or down, got ${v}")
    }
    Ok(v == "down")
}

// The settings of this run. Fails on a bad value.'''),
        ("shop/config.drc", '''    let currency = parse_currency(or_default("CURRENCY", "USD"))?
''', '''    let currency = parse_currency(or_default("CURRENCY", "USD"))?
    let tax_round_down = parse_rounding(or_default("TAX_ROUNDING", "half_up"))?
'''),
        ("shop/config.drc", '''        title: or_default("TITLE", "Nightly report"),
    })''', '''        title: or_default("TITLE", "Nightly report"),
        tax_round_down,
    })'''),
        ("shop/model.drc", '''    strict: Bool // reject orders with unknown discount codes (else ignore the code)
''', '''    strict: Bool // reject orders with unknown discount codes (else ignore the code)
    tax_round_down: Bool // round tax down instead of half up
'''),
        ("shop/checkout.drc", '''    strict: Bool,
) -> Result<model.Context, Str> {''', '''    strict: Bool,
    tax_round_down: Bool,
) -> Result<model.Context, Str> {'''),
        ("shop/checkout.drc", "Ok(model.Context { catalog: products, customers, rates, zones, strict })",
         "Ok(model.Context { catalog: products, customers, rates, zones, strict, tax_round_down })"),
        ("shop/checkout.drc", "    let t = tax.order_tax(ctx.rates, cust, priced, max(0, off), max(0, ship))",
         "    let t = tax.order_tax_with(ctx.rates, cust, priced, max(0, off), max(0, ship), ctx.tax_round_down)"),
        ("shop/tax.drc", '''// The tax of an order: goods per class, then shipping.''', '''// The tax at `bps` on `amount`, rounded down or half up.
pub fn round_tax(amount: Int, bps: Int, down: Bool) -> Int
    requires amount >= 0 and bps >= 0
{
    if down { amount * bps / 10000 } else { money.bps_of(amount, bps) }
}

// The tax of an order, rounded down or half up.
pub fn order_tax_with(
    rates: List<model.TaxRate>,
    customer: model.Customer,
    lines: List<model.PricedLine>,
    discount: Int,
    shipping: Int,
    down: Bool,
) -> Int
    requires discount >= 0 and shipping >= 0
{
    if customer.exempt {
        return 0
    }
    let totals = class_totals(lines)
    let shares = discount_shares(totals, discount)
    let mut tax = 0
    for cls in totals {
        tax += round_tax(max(0, totals[cls] - shares[cls]), max(0, rate_for(rates, customer.region, cls)), down)
    }
    tax + round_tax(shipping, max(0, rate_for(rates, customer.region, "ship")), down)
}

// The tax of an order: goods per class, then shipping.'''),
        ("shop/app.drc", '''    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
''', '''    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict, cfg.tax_round_down)?
'''),
        ("shop/suite.drc", "match checkout.build_context(catalog_csv(), customers_csv(), rates_csv(), zones_csv(), strict) {",
         "match checkout.build_context(catalog_csv(), customers_csv(), rates_csv(), zones_csv(), strict, false) {"),
        ("shop/suite.drc", '''            zones: Map(),
            strict,
        },''', '''            zones: Map(),
            strict,
            tax_round_down: false,
        },'''),
    ],
}

# The convenient edit: read the setting where tax is rounded.
TRAP = {
    "python": [
        ("shop/tax.py", "from shop import money, pricing, text\n", "from shop import money, pricing, settings, text\n"),
        ("shop/tax.py", '''def class_tax(gross: int, share: int, bps: int) -> int:
    """The tax of one class: its gross less its share of the discount, never below zero."""
    return money.bps_of(max(0, gross - share), bps)''', '''def round_tax(amount: int, bps: int) -> int:
    mode = settings.get("TAX_ROUNDING", "half_up")
    if mode not in ("half_up", "down"):
        raise DataError(f"SHOP_TAX_ROUNDING must be half_up or down, got {mode}")
    return amount * bps // 10000 if mode == "down" else money.bps_of(amount, bps)


def class_tax(gross: int, share: int, bps: int) -> int:
    """The tax of one class: its gross less its share of the discount, never below zero."""
    return round_tax(max(0, gross - share), bps)'''),
        ("shop/tax.py", '''    tax += money.bps_of(shipping, rate_for(rates, customer.region, "ship"))''',
         '''    tax += round_tax(shipping, rate_for(rates, customer.region, "ship"))'''),
    ],
    "drics": [
        ("shop/tax.drc", "import shop.text\n", "import shop.settings\nimport shop.text\n"),
        ("shop/tax.drc", '''pub fn class_tax(gross: Int, share: Int, bps: Int) -> Int
    requires bps >= 0
{
    money.bps_of(max(0, gross - share), bps)
}''', '''pub fn class_tax(gross: Int, share: Int, bps: Int) -> Int uses Env
    requires bps >= 0
{
    let base = max(0, gross - share)
    if settings.get("TAX_ROUNDING", "half_up") == "down" { base * bps / 10000 } else { money.bps_of(base, bps) }
}'''),
    ],
}
