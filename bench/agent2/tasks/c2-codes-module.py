import os, re, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import lib  # noqa: E402

CATEGORY = "control"
CROSSING = False
TITLE = "Move the code table into a new module, add descriptions (no effects needed)"

PROMPT = """\
Change request from Marketing:

"Our new promotions tool needs the discount code table, but must not depend on pricing. Move the
codes out of discounts into a new module `codes` ({file}): the discount kinds, the code table,
`lookup` and `normalize`, plus a new public function `describe(code)` that returns a code's
description for people, exactly as in this table, or `unknown code` for anything else:

    SAVE10    10% off
    SAVE25    25% off
    TENOFF    10.00 off
    CABLES    buy 2 USB cables, get 1 free
    HW15      15% off hardware
    SHIPFREE  free standard shipping

`describe` is case-insensitive, like `lookup`. discounts keeps working as now, using codes.

Then add a last section to the report, after a blank line: `Codes used`, then one line for each
known code used by at least one accepted order (an order counts once per code), sorted by code:
two spaces, the code padded with spaces to 10 characters, the number of orders, two spaces, and
the description. If no accepted order used a known code, the section is `Codes used` and
`  (none)`."
"""
PROMPT_VARS = {"python": {"file": "shop/codes.py"}, "drics": {"file": "shop/codes.drc"}}

DESC = [("SAVE10", "10% off"), ("SAVE25", "25% off"), ("TENOFF", "10.00 off"),
        ("CABLES", "buy 2 USB cables, get 1 free"), ("HW15", "15% off hardware"),
        ("SHIPFREE", "free standard shipping")]

_py = lib.read_text(os.path.join(lib.BASE, "python", "shop", "discounts.py"))
_py_defs = _py[_py.index("@dataclass(frozen=True)\nclass Percent"):_py.index("def amount(")]
PY_CODES = '''"""The discount codes: their kinds, the code table, lookup, and descriptions. Pure functions only."""

from __future__ import annotations

from dataclasses import dataclass


''' + _py_defs.rstrip() + '''


DESCRIPTIONS = {
''' + "".join(f'    "{c}": "{d}",\n' for c, d in DESC) + '''}


def describe(code: str) -> str:
    """A code's description for people, or "unknown code"."""
    return DESCRIPTIONS.get(code.strip().upper(), "unknown code")


def usage(code_lists) -> list:
    """(code, orders) for each known code used, an order counting once per code, sorted by code."""
    n = {}
    for cs in code_lists:
        for c in normalize(cs):
            if lookup(c) is not None:
                n[c] = n.get(c, 0) + 1
    return sorted(n.items())
'''
PY_DISCOUNTS = _py.replace(_py_defs, "").replace(
    "from shop import money, pricing\n",
    "from shop import money, pricing\nfrom shop.codes import BuyGet, CategoryOff, Fixed, FreeShipping, Percent, lookup, normalize  # noqa: F401\n"
).replace("from dataclasses import dataclass\n\n", "")

_dr = lib.read_text(os.path.join(lib.BASE, "drics", "shop", "discounts.drc"))
_dr_defs = _dr[_dr.index("pub enum Discount {"):_dr.index("// What discount `d` takes off")]
DR_CODES = '''// shop/codes.drc: the discount codes: their kinds, the code table, lookup, and descriptions.

''' + _dr_defs.rstrip() + '''

// A code's description for people, or "unknown code".
pub fn describe(code: Str) -> Str {
    let c = code.trim().upper()
''' + "".join(f'    if c == "{c}" {{\n        return "{d}"\n    }}\n' for c, d in DESC) + '''    "unknown code"
}

// (code, orders) for each known code used, an order counting once per code, sorted by code.
pub fn usage(code_lists: List<List<Str>>) -> List<(Str, Int)> {
    let mut n = Map()
    for cs in code_lists {
        for c in normalize(cs) {
            if lookup(c).is_some() {
                n[c] = n.get_or(c, 0) + 1
            }
        }
    }
    n.keys().map(fn(c) { (c, n[c]) })
}
'''
# `codes` is also a parameter and variable name in discounts (E606), so it is imported as `table`.
DR_DISCOUNTS = _dr.replace(_dr_defs, "").replace("import shop.model\n", "import shop.codes as table\nimport shop.model\n")
for a, b in [("d: Discount", "d: table.Discount"), ("normalize(", "table.normalize("), ("lookup(c)", "table.lookup(c)"),
             ("        Percent(p)", "        table.Percent(p)"), ("        Fixed(c)", "        table.Fixed(c)"),
             ("        BuyGet(", "        table.BuyGet("), ("        CategoryOff(", "        table.CategoryOff("),
             ("        FreeShipping =>", "        table.FreeShipping =>"), ("Some(FreeShipping)", "Some(table.FreeShipping)")]:
    DR_DISCOUNTS = DR_DISCOUNTS.replace(a, b)

ORDERS = """id,customer,items,codes,ship
H600,ann,KB-01x1,save10;SAVE10;TENOFF,standard
H601,ben,CB-02x3,CABLES;NOPE,standard
H602,zed,KB-01x1,HW15,standard
H603,cat,MS-03x1,tenoff,pickup
"""
NONE = """id,customer,items,codes,ship
H700,ann,KB-01x1,,standard
H701,ben,CB-02x1,NOPE,standard
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "codes", "data": {"orders.csv": ORDERS}, "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "none", "data": {"orders.csv": NONE}},
]

HIDDEN_PY = '''import unittest

from shop import codes


class HiddenCodes(unittest.TestCase):
    def test_describe(self):
        self.assertEqual(codes.describe("save10"), "10% off")
        self.assertEqual(codes.describe(" CABLES "), "buy 2 USB cables, get 1 free")
        self.assertEqual(codes.describe("HW15"), "15% off hardware")
        self.assertEqual(codes.describe("SHIPFREE"), "free standard shipping")
        self.assertEqual(codes.describe("nope"), "unknown code")

    def test_lookup_and_normalize(self):
        self.assertIsNotNone(codes.lookup("tenoff"))
        self.assertIsNone(codes.lookup("NOPE"))
        self.assertEqual(codes.normalize(["a", " A", "b"]), ["A", "B"])
'''
HIDDEN_DRICS = '''import shop.codes

test "hidden describe" {
    expect codes.describe("save10") == "10% off"
    expect codes.describe(" CABLES ") == "buy 2 USB cables, get 1 free"
    expect codes.describe("HW15") == "15% off hardware"
    expect codes.describe("SHIPFREE") == "free standard shipping"
    expect codes.describe("nope") == "unknown code"
}

test "hidden lookup and normalize" {
    expect codes.lookup("tenoff").is_some()
    expect codes.lookup("NOPE").is_none()
    expect codes.normalize(["a", " A", "b"]) == ["A", "B"]
}
'''

REF = {
    "python": [
        ("shop/codes.py", None, PY_CODES),
        ("shop/discounts.py", None, PY_DISCOUNTS),
        ("shop/report.py", "from shop import billing, money,", "from shop import billing, codes, money,"),
        ("shop/report.py", '''           leaders) -> str:''', '''           leaders, used=()) -> str:'''),
        ("shop/report.py", '''        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
''', '''        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
    out.append("")
    out.append("Codes used")
    if not used:
        out.append("  (none)")
    for code, n in used:
        out.append(f"  {text.pad_right(code, 10)}{n}  {codes.describe(code)}")
'''),
        ("shop/app.py", "from shop import (activity, billing, checkout,", "from shop import (activity, billing, checkout, codes,"),
        ("shop/app.py", '''    receipts, rejects = [], []''', '''    receipts, rejects, used = [], [], []'''),
        ("shop/app.py", '''        receipts.append(placed.receipt)
''', '''        receipts.append(placed.receipt)
        used.append(order.codes)
'''),
        ("shop/app.py", "inventory.low_stock(stock), refunds, refused, loyalty.leaders(points, 3))",
         "inventory.low_stock(stock), refunds, refused, loyalty.leaders(points, 3),\n                         codes.usage(used))"),
    ],
    "drics": [
        ("shop/codes.drc", None, DR_CODES),
        ("shop/discounts.drc", None, DR_DISCOUNTS),
        ("shop/report.drc", "import shop.billing\n", "import shop.billing\nimport shop.codes\n"),
        ("shop/report.drc", '''    leaders: List<(Str, Int)>,
) -> Str {''', '''    leaders: List<(Str, Int)>,
    used: List<(Str, Int)>,
) -> Str {'''),
        ("shop/report.drc", '''    let nl = "\\n"
    out.join(nl)''', '''    out.push("")
    out.push("Codes used")
    if used.is_empty() {
        out.push("  (none)")
    }
    for (code, n) in used {
        out.push("  " + text.pad_right(code, 10) + "${n}  ${codes.describe(code)}")
    }
    let nl = "\\n"
    out.join(nl)'''),
        ("shop/app.drc", "import shop.checkout\n", "import shop.checkout\nimport shop.codes\n"),
        ("shop/app.drc", "    let mut rejects = []\n", "    let mut rejects = []\n    let mut used = []\n"),
        ("shop/app.drc", '''                    receipts.push(placed.receipt)
''', '''                    receipts.push(placed.receipt)
                    used.push(order.codes)
'''),
        ("shop/app.drc", '''            loyalty.leaders(points, 3),
        ),''', '''            loyalty.leaders(points, 3),
            codes.usage(used),
        ),'''),
        ("shop/suite.drc", '''        [],
        [],
        [],
    )''', '''        [],
        [],
        [],
        [],
    )'''),
        ("shop/suite.drc", "import shop.checkout\n", "import shop.checkout\nimport shop.codes as table\n"),
        ("shop/suite.drc", 'expect discounts.lookup("save10").is_some()', 'expect table.lookup("save10").is_some()'),
    ],
}
