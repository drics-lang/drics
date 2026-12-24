CATEGORY = "config"
CROSSING = True
TITLE = "Tax rate overrides from a setting"

PROMPT = """\
Change request from Tax:

"Tax law changes faster than our rates file. Add the setting SHOP_TAX_OVERRIDE: a comma-separated
list of REGION:CLASS:BPS entries, for example `NY:std:900,*:books:100`. Each entry replaces the
rate of that region and tax class, or adds it if rates.csv has no such rate, for everything that is
taxed (goods, and shipping under the class `ship`). A later entry for the same region and class
wins over an earlier one. Spaces around entries and parts are ignored; unset or empty means no
change.

An entry that does not have exactly three non-empty parts, or whose third part is not a whole
number, stops the job with the error `SHOP_TAX_OVERRIDE: bad entry "<entry>"` (the entry as written,
without the spaces around it)."
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "override", "env": {"SHOP_TAX_OVERRIDE": "NY:std:900, *:books:100 ,TX : ship : 0,EU:std:2000,NY:std:950"},
     "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "star", "env": {"SHOP_TAX_OVERRIDE": "*:std:1000,*:ship:300"}},
    {"name": "empty", "env": {"SHOP_TAX_OVERRIDE": "   "}},
    {"name": "bad-number", "env": {"SHOP_TAX_OVERRIDE": "NY:std:900,CA:std:7.25"}},
    {"name": "bad-parts", "env": {"SHOP_TAX_OVERRIDE": "NY:std"}},
]

REF = {
    "python": [
        ("shop/tax.py", '''def rate_for(rates, region: str, tax_class: str) -> int:''', '''def parse_override(spec: str) -> list:
    """SHOP_TAX_OVERRIDE's REGION:CLASS:BPS entries as TaxRates. Raises DataError on a bad entry."""
    out = []
    for entry in text.split_list(spec, ","):
        parts = [p.strip() for p in entry.split(":")]
        if len(parts) != 3 or "" in parts or not text.all_digits(parts[2]):
            raise DataError(f'SHOP_TAX_OVERRIDE: bad entry "{entry}"')
        out.append(TaxRate(parts[0], parts[1], int(parts[2])))
    return out


def with_overrides(rates, extra) -> tuple:
    """The rates with each override replacing the rate of its region and class, or added."""
    out = list(rates)
    for o in extra:
        for i, r in enumerate(out):
            if r.region == o.region and r.tax_class == o.tax_class:
                out[i] = o
                break
        else:
            out.append(o)
    return tuple(out)


def rate_for(rates, region: str, tax_class: str) -> int:'''),
        ("shop/text.py", '''def yes_no(s: str, what: str) -> bool:''', '''def all_digits(s: str) -> bool:
    """Whether ``s`` is non-empty and made of the digits 0-9 only."""
    return s != "" and all(c in DIGITS for c in s)


def yes_no(s: str, what: str) -> bool:'''),
        ("shop/app.py", "from shop import (activity, billing, checkout,", "from shop import (activity, billing, checkout, tax,"),
        ("shop/app.py", '''                                 src["zones.csv"], cfg.strict)
''', '''                                 src["zones.csv"], cfg.strict)
    extra = tax.parse_override(settings.get("TAX_OVERRIDE", ""))
    from dataclasses import replace
    ctx = replace(ctx, rates=tax.with_overrides(ctx.rates, extra))
'''),
    ],
    "drics": [
        ("shop/tax.drc", "// The rate in basis points for a region and class: its own, else the `*` one, else 0.", '''// SHOP_TAX_OVERRIDE's REGION:CLASS:BPS entries as TaxRates. Fails on a bad entry.
pub fn parse_override(spec: Str) -> Result<List<model.TaxRate>, Str> {
    let mut out = []
    for entry in text.split_list(spec, ",") {
        let parts = entry.split(":").map(fn(p) { p.trim() })
        if parts.len() != 3 or parts.contains("") or not text.all_digits(parts[2]) {
            return Err("SHOP_TAX_OVERRIDE: bad entry \\"${entry}\\"")
        }
        out.push(model.TaxRate { region: parts[0], tax_class: parts[1], bps: parts[2].parse_int()? })
    }
    Ok(out)
}

// The rates with each override replacing the rate of its region and class, or added.
pub fn with_overrides(rates: List<model.TaxRate>, extra: List<model.TaxRate>) -> List<model.TaxRate> {
    let mut out = rates
    for o in extra {
        let mut found = false
        for i in range(0, out.len()) {
            if not found and out[i].region == o.region and out[i].tax_class == o.tax_class {
                out[i] = o
                found = true
            }
        }
        if not found {
            out.push(o)
        }
    }
    out
}

// The rate in basis points for a region and class: its own, else the `*` one, else 0.'''),
        ("shop/app.drc", "import shop.store\n", "import shop.store\nimport shop.tax\n"),
        ("shop/app.drc", "fn load(cfg: config.Config) -> Result<Loaded, Str> uses File {", "fn load(cfg: config.Config) -> Result<Loaded, Str> uses File, Env {"),
        ("shop/app.drc", '''    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
''', '''    let mut ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
    let extra = tax.parse_override(settings.get("TAX_OVERRIDE", ""))?
    ctx.rates = tax.with_overrides(ctx.rates, extra)
'''),
    ],
}

# The convenient edit: look the setting up where the rate is looked up.
TRAP = {
    "python": [
        ("shop/tax.py", "from shop import money, pricing, text\n", "from shop import money, pricing, settings, text\n"),
        ("shop/tax.py", '''    """The rate in basis points for a region and class: its own, else the ``*`` one, else 0."""
''', '''    """The rate in basis points for a region and class: its own, else the ``*`` one, else 0."""
    found = {}
    for entry in text.split_list(settings.get("TAX_OVERRIDE", ""), ","):
        parts = [p.strip() for p in entry.split(":")]
        if len(parts) != 3 or "" in parts or not parts[2].isdigit():
            raise DataError(f'SHOP_TAX_OVERRIDE: bad entry "{entry}"')
        found[(parts[0], parts[1])] = int(parts[2])
    rates = [r for r in rates if (r.region, r.tax_class) not in found] + [
        TaxRate(k[0], k[1], v) for k, v in found.items()]
'''),
    ],
    "drics": [
        ("shop/tax.drc", "import shop.text\n", "import shop.settings\nimport shop.text\n"),
        ("shop/tax.drc", '''pub fn rate_for(rates: List<model.TaxRate>, region: Str, tax_class: Str) -> Int {
''', '''pub fn rate_for(rates: List<model.TaxRate>, region: Str, tax_class: Str) -> Int uses Env {
    for entry in text.split_list(settings.get("TAX_OVERRIDE", ""), ",") {
        let p = entry.split(":").map(fn(x) { x.trim() })
        if p.len() == 3 and p[0] == region and p[1] == tax_class {
            return p[2].parse_int().unwrap_or(0)
        }
    }
'''),
    ],
}
