CATEGORY = "contracts"
TITLE = "Charm prices: totals that end in 99 cents"

PROMPT = """\
Change request from Marketing:

"We want charm prices. After tax, lower each accepted order's total to the largest amount that

  - ends in 99 cents ($65.99, $0.99, ...),
  - is at most the total, and
  - is at least the order's pre-tax amount (subtotal - discount).

If no amount meets all three, the total stays as it is. Add this as a pure function

    {sig}

where `floor` is the pre-tax amount, and use it in checkout: the receipt's subtotal, discount and
tax stay as computed today, and its total becomes the charmed one. The report's revenue and the
ORDER audit lines then show the new totals. A charmed total is never negative, never above the
total and never below the floor."
"""
PROMPT_VARS = {"drics": {"sig": "fn charm(total: Int, floor: Int) -> Int"},
               "python": {"sig": "def charm(total: int, floor: int) -> int     (in shop/pricing.py)"}}

ORDERS = """id,customer,items,codes
L100,ann,FS-00x3,
L101,ben,ST-05x1,
L102,cat,KB-01x1;CB-02x3,SAVE10
L103,dan,CB-02x1,TENOFF
L104,eve,BK-04x1,
L105,fay,MS-03x2;ST-05x3,SAVE25
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "edges", "data": {"orders.csv": ORDERS}},
    {"name": "edges-notax", "data": {"orders.csv": ORDERS}, "env": {"SHOP_TAX_BPS": "0"}},
    {"name": "edges-hightax", "data": {"orders.csv": ORDERS}, "env": {"SHOP_TAX_BPS": "2500"}},
]

REF = {
    "drics": [
        ("shop.drc", """// ===== discounts =====""", """// The largest amount that ends in 99 cents, is at most `total` and at least `floor`; or
// `total` itself when there is none.
fn charm(total: Int, floor: Int) -> Int
    requires total >= 0 and total <= 1000000000000
    ensures result <= total and (result == total or (result % 100 == 99 and result >= floor))
{
    let c = (total + 1) / 100 * 100 - 1
    if c < 0 or c < floor { total } else { c }
}

// ===== discounts ====="""),
        ("shop.drc", """        tax: t, total: sub - off + t,
    }""", """        tax: t, total: charm(sub - off + t, sub - off),
    }"""),
        ("shop.drc", """    expect r.subtotal == 6796 and r.discount == 679 and r.tax == 489 and r.total == 6606""",
         """    expect r.subtotal == 6796 and r.discount == 679 and r.tax == 489 and r.total == 6599"""),
        ("shop.drc", """    expect batch_events(os, b) == ["ORDER A1 test 3780", "REJECT A2 not enough BK-04: have 1, need 5", "ORDER A3 test 3780"]""",
         """    expect batch_events(os, b) == ["ORDER A1 test 3699", "REJECT A2 not enough BK-04: have 1, need 5", "ORDER A3 test 3699"]"""),
        ("shop.drc", """    expect text.contains("Revenue: $66.06 (tax $4.89, discounts $6.79)\\n")""",
         """    expect text.contains("Revenue: $65.99 (tax $4.89, discounts $6.79)\\n")"""),
    ],
    "python": [
        ("shop/pricing.py", '''def tax(amount: int, bps: int) -> int:''', '''def charm(total: int, floor: int) -> int:
    """The largest amount that ends in 99 cents, is at most ``total`` and at least ``floor``;
    or ``total`` itself when there is none. Pure."""
    c = (total + 1) // 100 * 100 - 1
    return total if c < 0 or c < floor else c


def tax(amount: int, bps: int) -> int:'''),
        ("shop/checkout.py", "from shop.pricing import PricedLine, price_line, subtotal, tax",
         "from shop.pricing import PricedLine, charm, price_line, subtotal, tax"),
        ("shop/checkout.py", """                discount=off, tax=t, total=sub - off + t)""",
         """                discount=off, tax=t, total=charm(sub - off + t, sub - off))"""),
        ("tests/test_checkout.py", "(r.subtotal, r.discount, r.tax, r.total), (6796, 679, 489, 6606))",
         "(r.subtotal, r.discount, r.tax, r.total), (6796, 679, 489, 6599))"),
        ("tests/test_checkout.py", """["ORDER A1 test 3780", "REJECT A2 not enough BK-04: have 1, need 5",
                                                "ORDER A3 test 3780"]""", """["ORDER A1 test 3699", "REJECT A2 not enough BK-04: have 1, need 5",
                                                "ORDER A3 test 3699"]"""),
        ("tests/test_checkout.py", '''self.assertIn("Revenue: $66.06 (tax $4.89, discounts $6.79)\\n", text)''',
         '''self.assertIn("Revenue: $65.99 (tax $4.89, discounts $6.79)\\n", text)'''),
    ],
}

CASES = [((6606, 6117), 6599), ((6599, 6000), 6599), ((6600, 6000), 6599), ((6650, 6620), 6650),
         ((0, 0), 0), ((99, 0), 99), ((98, 0), 98), ((100, 0), 99), ((199, 199), 199), ((250, 250), 250),
         ((1000, 950), 999), ((1099, 1099), 1099), ((5, 5), 5), ((100099, 0), 100099), ((100100, 100000), 100099)]

HIDDEN_DRICS = 'test "hidden charm values" {\n' + "".join(
    f"    expect charm({a}, {b}) == {w}\n" for (a, b), w in CASES) + "}\n"

HIDDEN_PY = '''
import unittest

from shop.pricing import charm


class HiddenCharm(unittest.TestCase):
    def test_hidden_charm_values(self):
        for (a, b), w in ''' + repr(CASES) + ''':
            self.assertEqual(charm(a, b), w, (a, b))
'''
