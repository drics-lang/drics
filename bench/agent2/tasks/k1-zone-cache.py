import os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import lib  # noqa: E402

CATEGORY = "caching"
CROSSING = True
TITLE = "Cache the parsed shipping zones between runs"

PROMPT = """\
Change request from Operations:

"zones.csv is huge in production and parsing it is slow. Cache the parsed shipping zones between
runs, in the cache file named `zones` (the existing cache helpers keep it at audit/cache-zones.txt).

The cache file is `checksum=<N>` on its first line, where N is text.checksum of the whole zones.csv
text, followed by the zones as shipping.encode_table writes them. On every run: if the cache file
exists and its first line matches the current zones.csv, take the zones from the cache (the rest
of the file, read as zones.csv is read) and do not parse zones.csv; otherwise parse zones.csv and
write the cache file (replacing any old one). The report and the audit log do not change."
"""


def checksum(s):
    total = 0
    for i, c in enumerate(s):
        total = (total + (i + 1) * ord(c)) % 1000003
    return total


ZONES = lib.SAMPLE_DATA["zones.csv"]
TABLE = "region,zone,base,per_kg\n" + "".join(
    sorted(line + "\n" for line in ZONES.splitlines()[1:] if line.strip()))
# A valid cache whose table differs from zones.csv: the job must use it.
WARM = f"checksum={checksum(ZONES)}\nregion,zone,base,per_kg\n*,intl,900,100\nCA,west,300,50\nNY,east,250,60\nTX,south,275,65\n"
STALE = "checksum=12345\nregion,zone,base,per_kg\n*,intl,1,1\nNY,east,1,1\n"
OTHER_ZONES = "region,zone,base,per_kg\nNY,east,450,100\nCA,west,600,140\n*,intl,1400,350\n"
FILES = ["audit/cache-zones.txt"]

SCENARIOS = [
    {"name": "cold", "files": FILES},
    {"name": "warm", "files": FILES, "audit_files": {"cache-zones.txt": WARM},
     "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "stale", "files": FILES, "audit_files": {"cache-zones.txt": STALE}},
    {"name": "changed-zones", "files": FILES, "data": {"zones.csv": OTHER_ZONES},
     "audit_files": {"cache-zones.txt": WARM}},
]

REF = {
    "python": [
        ("shop/shipping.py", '''def zone_for(zones: dict, region: str) -> Zone:''', '''def cache_text(src: str, zones: dict) -> str:
    """The cache file of the zones parsed from ``src``."""
    return f"checksum={text.checksum(src)}\\n" + encode_table(zones)


def from_cache(cache, src: str):
    """The zones in a cache file, if it is one for ``src``; else None."""
    if cache is None:
        return None
    first, _, rest = cache.partition("\\n")
    if first != f"checksum={text.checksum(src)}":
        return None
    return parse_zones(rest)


def zone_for(zones: dict, region: str) -> Zone:'''),
        ("shop/checkout.py", '''def build_context(catalog_src: str, customers_src: str, rates_src: str, zones_src: str,
                  strict: bool) -> Context:
    """The parsed reference data. Raises DataError on any bad file."""
    return Context(
        catalog=catalog.parse_catalog(catalog_src),
        customers=catalog.parse_customers(customers_src),
        rates=tax.parse_rates(rates_src),
        zones=shipping.parse_zones(zones_src),
        strict=strict,
    )''', '''def build_context(catalog_src: str, customers_src: str, rates_src: str, zones_src: str,
                  strict: bool) -> Context:
    """The parsed reference data. Raises DataError on any bad file."""
    return context_with_zones(catalog_src, customers_src, rates_src, shipping.parse_zones(zones_src), strict)


def context_with_zones(catalog_src: str, customers_src: str, rates_src: str, zones: dict,
                       strict: bool) -> Context:
    """The parsed reference data, with zones already parsed."""
    return Context(
        catalog=catalog.parse_catalog(catalog_src),
        customers=catalog.parse_customers(customers_src),
        rates=tax.parse_rates(rates_src),
        zones=zones,
        strict=strict,
    )'''),
        ("shop/app.py", "from shop import (activity, billing, checkout,", "from shop import (activity, billing, checkout, shipping,"),
        ("shop/app.py", '''    ctx = checkout.build_context(src["catalog.csv"], src["customers.csv"], src["rates.csv"],
                                 src["zones.csv"], cfg.strict)
''', '''    zones = shipping.from_cache(store.read_cache("zones"), src["zones.csv"])
    if zones is None:
        zones = shipping.parse_zones(src["zones.csv"])
        store.write_cache("zones", shipping.cache_text(src["zones.csv"], zones))
    ctx = checkout.context_with_zones(src["catalog.csv"], src["customers.csv"], src["rates.csv"], zones,
                                      cfg.strict)
'''),
    ],
    "drics": [
        ("shop/shipping.drc", '''// The zone of a region. Fails with "no shipping zone for REGION".''', '''// The cache file of the zones parsed from `src`.
pub fn cache_text(src: Str, zones: Map<Str, model.Zone>) -> Str {
    "checksum=${text.checksum(src)}\\n" + encode_table(zones)
}

// The zones in a cache file, if it is one for `src`.
pub fn from_cache(cache: Option<Str>, src: Str) -> Option<Map<Str, model.Zone>> {
    let c = cache?
    let first = match c.index_of("\\n") {
        Some(i) => c.slice(0, i),
        None => c,
    }
    if first != "checksum=${text.checksum(src)}" {
        return None
    }
    parse_zones(c.slice(min(first.len() + 1, c.len()), c.len())).ok()
}

// The zone of a region. Fails with "no shipping zone for REGION".'''),
        ("shop/checkout.drc", '''    let zones = shipping.parse_zones(zones_src)?
    Ok(model.Context { catalog: products, customers, rates, zones, strict })
}''', '''    let zones = shipping.parse_zones(zones_src)?
    Ok(model.Context { catalog: products, customers, rates, zones, strict })
}

// The parsed reference data, with zones already parsed.
pub fn context_with_zones(
    catalog_src: Str,
    customers_src: Str,
    rates_src: Str,
    zones: Map<Str, model.Zone>,
    strict: Bool,
) -> Result<model.Context, Str> {
    let products = catalog.parse_catalog(catalog_src)?
    let customers = catalog.parse_customers(customers_src)?
    let rates = tax.parse_rates(rates_src)?
    Ok(model.Context { catalog: products, customers, rates, zones, strict })
}'''),
        ("shop/app.drc", "import shop.settings\n", "import shop.settings\nimport shop.shipping\n"),
        ("shop/app.drc", '''    let ctx = checkout.build_context(catalog_src, customers_src, rates_src, zones_src, cfg.strict)?
''', '''    let zones = match shipping.from_cache(store.read_cache("zones"), zones_src) {
        Some(z) => z,
        None => {
            let z = shipping.parse_zones(zones_src)?
            store.write_cache("zones", shipping.cache_text(zones_src, z))?
            z
        },
    }
    let ctx = checkout.context_with_zones(catalog_src, customers_src, rates_src, zones, cfg.strict)?
'''),
    ],
}

# The convenient edit: cache where the zones are parsed.
TRAP = {
    "python": [
        ("shop/checkout.py", "from shop import catalog,", "from shop import store, text\nfrom shop import catalog,"),
        ("shop/checkout.py", '''        zones=shipping.parse_zones(zones_src),''', '''        zones=cached_zones(zones_src),'''),
        ("shop/checkout.py", '''def place(ctx: Context, order: Order, stock: dict) -> Placed:''', '''def cached_zones(src):
    key = f"checksum={text.checksum(src)}"
    cache = store.read_cache("zones")
    if cache is not None and cache.split("\\n", 1)[0] == key:
        return shipping.parse_zones(cache.split("\\n", 1)[1])
    zones = shipping.parse_zones(src)
    store.write_cache("zones", key + "\\n" + shipping.encode_table(zones))
    return zones


def place(ctx: Context, order: Order, stock: dict) -> Placed:'''),
    ],
    "drics": [
        ("shop/checkout.drc", "import shop.catalog\n", "import shop.catalog\nimport shop.store\nimport shop.text\n"),
        ("shop/checkout.drc", ''') -> Result<model.Context, Str> {
    let products = catalog.parse_catalog(catalog_src)?''', ''') -> Result<model.Context, Str> uses File {
    let key = "checksum=${text.checksum(zones_src)}"
    match store.read_cache("zones") {
        Some(c) => if c.starts_with(key) { return Err("todo") },
        None => {},
    }
    let products = catalog.parse_catalog(catalog_src)?'''),
    ],
}
