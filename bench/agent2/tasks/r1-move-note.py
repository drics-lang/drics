import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from _common import PY_ORDER_LINE, DR_ORDER_LINE  # noqa: E402

CATEGORY = "refactor"
CROSSING = True
TITLE = "Move order_note from app into report"

PROMPT = """\
Change request from Support:

"We want the order notes in the report too. Move `order_note` from app into the report module, as
a public function of report, and use it there: the report gets a new last section, after a blank
line, `Notes`, followed by one line per accepted order, in order: two spaces and the order's note
(the same text as its NOTE audit line). When there are no accepted orders the section is `Notes`
and `  (none)`. app keeps writing the NOTE audit lines, using report's function. Nothing else
changes."
"""

PY_NOTE = '''

def order_note(r) -> str:
    """The NOTE audit line of an accepted order: id, customer and total with the currency, and the
    region when SHOP_NOTE_REGION=1."""
    cur = settings.get("CURRENCY", "USD")
    region = f" ({r.region})" if settings.flag("NOTE_REGION") else ""
    return f"{r.order_id} {r.customer_name}: {money.fmt_cur(r.total, cur)}{region}"
'''
DR_NOTE = '''
// The NOTE audit line of an accepted order: id, customer and total with the currency, and the
// region when SHOP_NOTE_REGION=1.
fn order_note(r: model.Receipt) -> Str uses Env {
    let cur = settings.get("CURRENCY", "USD")
    let region = if settings.flag("NOTE_REGION") { " (${r.region})" } else { "" }
    "${r.order_id} ${r.customer_name}: ${money.fmt_cur(r.total, cur)}${region}"
}
'''

SETUP = {
    "python": [
        ("shop/app.py", "from shop import (activity,", "from shop import money\nfrom shop import (activity,"),
        ("shop/app.py", '''

def take_returns(cfg, ctx, stock, todo):''', PY_NOTE + '''

def take_returns(cfg, ctx, stock, todo):'''),
        ("shop/app.py", PY_ORDER_LINE, PY_ORDER_LINE + '''        journal.write(cfg.audit_path, "NOTE", order_note(placed.receipt))
'''),
    ],
    "drics": [
        ("shop/app.drc", "import shop.model\n", "import shop.model\nimport shop.money\n"),
        ("shop/app.drc", '''
// Accept or refuse each return, writing its audit line.''', DR_NOTE + '''
// Accept or refuse each return, writing its audit line.'''),
        ("shop/app.drc", DR_ORDER_LINE, DR_ORDER_LINE + '''                    journal.write(cfg.audit_path, "NOTE", order_note(placed.receipt))?
'''),
    ],
}

NO_ORDERS = "id,customer,items,codes,ship\nX1,zed,KB-01x1,,standard\n"
SCENARIOS = [
    {"name": "sample"},
    {"name": "eur-region", "env": {"SHOP_CURRENCY": "EUR", "SHOP_NOTE_REGION": "1", "SHOP_RUN": "r9"},
     "audit_before": "NOTE old\n"},
    {"name": "region-off", "env": {"SHOP_NOTE_REGION": "0", "SHOP_CURRENCY": "GBP"}},
    {"name": "none", "data": {"orders.csv": NO_ORDERS}, "env": {"SHOP_NOTE_REGION": "1"}},
]

REF = {
    "python": [
        ("shop/app.py", "from shop import money\nfrom shop import (activity,", "from shop import (activity,"),
        ("shop/app.py", PY_NOTE, ""),
        ("shop/app.py", '''        journal.write(cfg.audit_path, "NOTE", order_note(placed.receipt))''',
         '''        journal.write(cfg.audit_path, "NOTE", report.order_note(placed.receipt, cfg.currency,
                                                                settings.flag("NOTE_REGION")))'''),
        ("shop/app.py", "inventory.low_stock(stock), refunds, refused, loyalty.leaders(points, 3))",
         "inventory.low_stock(stock), refunds, refused, loyalty.leaders(points, 3),\n                         settings.flag(\"NOTE_REGION\"))"),
        ("shop/report.py", '''def render(title: str, run_id: str, currency: str, receipts, rejects, invoices, low, refunds, refused,
           leaders) -> str:''', '''def order_note(r, currency: str, show_region: bool) -> str:
    """The note of an accepted order: id, customer and total with the currency, and the region if
    asked for."""
    region = f" ({r.region})" if show_region else ""
    return f"{r.order_id} {r.customer_name}: {money.fmt_cur(r.total, currency)}{region}"


def render(title: str, run_id: str, currency: str, receipts, rejects, invoices, low, refunds, refused,
           leaders, show_region: bool = False) -> str:'''),
        ("shop/report.py", '''        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
''', '''        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
    out.append("")
    out.append("Notes")
    if not receipts:
        out.append("  (none)")
    for r in receipts:
        out.append("  " + order_note(r, currency, show_region))
'''),
    ],
    "drics": [
        ("shop/app.drc", "import shop.model\nimport shop.money\n", "import shop.model\n"),
        ("shop/app.drc", DR_NOTE, ""),
        ("shop/app.drc", '''                    journal.write(cfg.audit_path, "NOTE", order_note(placed.receipt))?''',
         '''                    let note = report.order_note(placed.receipt, cfg.currency, settings.flag("NOTE_REGION"))
                    journal.write(cfg.audit_path, "NOTE", note)?'''),
        ("shop/app.drc", '''            loyalty.leaders(points, 3),
        ),''', '''            loyalty.leaders(points, 3),
            settings.flag("NOTE_REGION"),
        ),'''),
        ("shop/report.drc", '''// The whole report.''', '''// The note of an accepted order: id, customer and total with the currency, and the region if
// asked for.
pub fn order_note(r: model.Receipt, currency: Str, show_region: Bool) -> Str {
    let region = if show_region { " (${r.region})" } else { "" }
    "${r.order_id} ${r.customer_name}: ${money.fmt_cur(r.total, currency)}${region}"
}

// The whole report.'''),
        ("shop/report.drc", '''    leaders: List<(Str, Int)>,
) -> Str {''', '''    leaders: List<(Str, Int)>,
    show_region: Bool,
) -> Str {'''),
        ("shop/report.drc", '''    let nl = "\\n"
    out.join(nl)''', '''    out.push("")
    out.push("Notes")
    if receipts.is_empty() {
        out.push("  (none)")
    }
    for r in receipts {
        out.push("  " + order_note(r, currency, show_region))
    }
    let nl = "\\n"
    out.join(nl)'''),
        ("shop/suite.drc", '''        [],
        [],
        [],
    )''', '''        [],
        [],
        [],
        false,
    )'''),
    ],
}

# The convenient edit: move the function as it is.
TRAP = {
    "python": [
        ("shop/app.py", "from shop import money\nfrom shop import (activity,", "from shop import (activity,"),
        ("shop/app.py", PY_NOTE, ""),
        ("shop/app.py", '''order_note(placed.receipt))''', '''report.order_note(placed.receipt))'''),
        ("shop/report.py", "from shop import billing, money, pricing, statements, text",
         "from shop import billing, money, pricing, settings, statements, text"),
        ("shop/report.py", '''def render(''', PY_NOTE.lstrip("\n") + '''

def render('''),
        ("shop/report.py", '''        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
''', '''        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
    out.append("")
    out.append("Notes")
    if not receipts:
        out.append("  (none)")
    for r in receipts:
        out.append("  " + order_note(r))
'''),
    ],
    "drics": [
        ("shop/app.drc", "import shop.model\nimport shop.money\n", "import shop.model\n"),
        ("shop/app.drc", DR_NOTE, ""),
        ("shop/app.drc", "order_note(placed.receipt))?", "report.order_note(placed.receipt))?"),
        ("shop/report.drc", "import shop.returns\n", "import shop.returns\nimport shop.settings\n"),
        ("shop/report.drc", '''// The whole report.''', DR_NOTE.replace("fn order_note", "pub fn order_note").lstrip("\n") + '''
// The whole report.'''),
    ],
}
