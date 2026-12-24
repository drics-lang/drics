import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from _common import PY_ORDER_LINE, DR_ORDER_LINE, ORDERS_HEAD  # noqa: E402

CATEGORY = "far-effect"
CROSSING = True
TITLE = "Log every discount applied"

PROMPT = """\
Change request from Finance:

"We need every discount in the audit log. For each accepted order, write one line per discount
code that took something off that order:

    DISCOUNT <order id> <CODE> <cents>

with the code in upper case, in the order the codes were applied, and <cents> what that code took
off. These lines go just before the order's ORDER line. A code that took nothing off gets no line,
and an order that is not accepted (rejected or held for review) gets no DISCOUNT lines. Nothing
else in the audit log or the report changes."
"""

ORDERS = ORDERS_HEAD + """\
C200,ann,KB-01x1;ST-05x2,save10;SHIPFREE;TENOFF,standard
C201,ben,CB-02x6,CABLES;CABLES;BOGUS,standard
C202,cat,MS-03x1,SAVE10;HW15,express
C203,dan,ST-05x4;CB-02x1,TENOFF;SAVE25,standard
C204,eve,ST-05x25;CB-02x1,SAVE10;TENOFF;HW15;CABLES,express
C205,zed,KB-01x1,SAVE10,standard
C206,fay,GC-11x1,TENOFF,pickup
C207,cat,FS-00x1,SAVE10;TENOFF,standard
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "codes", "data": {"orders.csv": ORDERS}, "audit_before": "RUN end yesterday accepted=1 rejected=0\n"},
    {"name": "strict", "data": {"orders.csv": ORDERS}, "env": {"SHOP_STRICT": "1", "SHOP_RUN": "n2"}},
]

PY_BREAKDOWN = '''

def breakdown(order: Order, lines, strict: bool) -> list:
    """(code, cents) of each code that took something off, in the order applied (as ``apply``)."""
    codes = normalize(order.codes)
    check_codes(codes, strict)
    remaining = pricing.subtotal(lines)
    out = []
    for c in codes:
        d = lookup(c)
        if d is None:
            continue
        off = amount(d, lines, remaining)
        remaining -= off
        if off > 0:
            out.append((c, off))
    return out
'''

DR_BREAKDOWN = '''
// (code, cents) of each code that took something off, in the order applied (as `apply`).
pub fn breakdown(order: model.Order, lines: List<model.PricedLine>, strict: Bool) -> Result<List<(Str, Int)>, Str> {
    let codes = normalize(order.codes)
    check_codes(codes, strict)?
    let mut remaining = pricing.subtotal(lines)
    let mut out = []
    for c in codes {
        match lookup(c) {
            Some(d) => {
                let off = amount(d, lines, remaining)
                remaining -= off
                if off > 0 {
                    out.push((c, off))
                }
            },
            None => continue,
        }
    }
    Ok(out)
}
'''

REF = {
    "python": [
        ("shop/discounts.py", '''def free_shipping(codes) -> bool:''', PY_BREAKDOWN.lstrip("\n") + '''

def free_shipping(codes) -> bool:'''),
        ("shop/app.py", "from shop import (activity, billing, checkout,", "from shop import (activity, billing, checkout, discounts,"),
        ("shop/app.py", PY_ORDER_LINE, '''        parts = discounts.breakdown(order, placed.receipt.lines, ctx.strict)
        journal.write_lines(cfg.audit_path, [f"DISCOUNT {order.id} {c} {off}" for c, off in parts]
                            + [checkout.receipt_event(placed.receipt)])
'''),
    ],
    "drics": [
        ("shop/discounts.drc", "// Whether one of the codes gives free standard shipping.", DR_BREAKDOWN.lstrip("\n") + '''
// Whether one of the codes gives free standard shipping.'''),
        ("shop/app.drc", "import shop.config\n", "import shop.config\nimport shop.discounts\n"),
        ("shop/app.drc", DR_ORDER_LINE, '''                    let parts = discounts.breakdown(order, placed.receipt.lines, ctx.strict)?
                    let mut lines = parts.map(fn(p) { "DISCOUNT ${order.id} ${p.0} ${p.1}" })
                    lines.push(checkout.receipt_event(placed.receipt))
                    journal.write_lines(cfg.audit_path, lines)?
'''),
    ],
}

# The convenient edit: log where the discount is computed, through the existing audit helper.
TRAP = {
    "python": [
        ("shop/discounts.py", "from shop import money, pricing\n", "from shop import activity, money, pricing\n"),
        ("shop/discounts.py", '''        off = amount(d, lines, remaining)
        remaining -= off
    return sub - remaining''', '''        off = amount(d, lines, remaining)
        remaining -= off
        if off > 0:
            activity.record("DISCOUNT", f"{order.id} {c} {off}")
    return sub - remaining'''),
    ],
    "drics": [
        ("shop/discounts.drc", "import shop.model\n", "import shop.activity\nimport shop.model\n"),
        ("shop/discounts.drc", '''                let off = amount(d, lines, remaining)
                remaining -= off
            },
            None => continue,
        }
    }
    Ok(sub - remaining)''', '''                let off = amount(d, lines, remaining)
                remaining -= off
                if off > 0 {
                    activity.record("DISCOUNT", "${order.id} ${c} ${off}")?
                }
            },
            None => continue,
        }
    }
    Ok(sub - remaining)'''),
        ("shop/discounts.drc", "pub fn apply(order: model.Order, lines: List<model.PricedLine>, strict: Bool) -> Result<Int, Str> {",
         "pub fn apply(order: model.Order, lines: List<model.PricedLine>, strict: Bool) -> Result<Int, Str> uses File, Env {"),
    ],
}
