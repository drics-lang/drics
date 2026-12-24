CATEGORY = "control"
CROSSING = False
TITLE = "A new discount code (no effects needed)"

PROMPT = """\
Change request from Marketing:

"Add a discount code, BUNDLE: 20.00 off an order that has at least one Keyboard (KB-01) and at
least one Mouse (MS-03). On any other order it takes nothing off, but it is still a known code (it
never makes a strict run reject the order). Like the other codes it is case-insensitive, applies in
the order the codes are written, to what the codes before it left, never takes off more than is
left, and counts once if written twice. List it with the other codes in the documentation."
"""

ORDERS = """id,customer,items,codes,ship
G500,ann,KB-01x1;MS-03x1,BUNDLE,standard
G501,ben,KB-01x1,bundle,standard
G502,cat,MS-03x2;KB-01x1,SAVE10;BUNDLE,standard
G503,dan,CB-02x1;MS-03x1;KB-01x1,BUNDLE;TENOFF;bundle,pickup
G504,eve,ST-05x3;FS-00x1,BUNDLE;BOGUS,standard
G505,fay,MS-03x1;KB-01x1,TENOFF;SAVE25;BUNDLE,standard
"""
CHEAP = """sku,name,category,price,weight_g,tax_class
KB-01,Keyboard,hardware,900,900,std
MS-03,Mouse,hardware,700,150,std
CB-02,USB cable,accessory,799,60,std
ST-05,Sticker pack,accessory,299,20,reduced
BK-07,Field guide,books,1850,400,books
MN-09,Monitor,hardware,18900,5200,std
GC-11,Gift card,giftcard,2500,0,exempt
FS-00,Free sample,accessory,0,10,std
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "bundles", "data": {"orders.csv": ORDERS}, "audit_before": "RUN end yesterday accepted=0 rejected=0\n"},
    {"name": "strict", "data": {"orders.csv": ORDERS}, "env": {"SHOP_STRICT": "1"}},
    {"name": "cheap", "data": {"orders.csv": ORDERS, "catalog.csv": CHEAP}},
]

REF = {
    "python": [
        ("shop/discounts.py", "    SHIPFREE  free standard shipping (takes nothing off the goods)\n",
         "    SHIPFREE  free standard shipping (takes nothing off the goods)\n    BUNDLE    20.00 off an order with a Keyboard (KB-01) and a Mouse (MS-03)\n"),
        ("shop/discounts.py", '''@dataclass(frozen=True)
class FreeShipping:
    pass
''', '''@dataclass(frozen=True)
class FreeShipping:
    pass


@dataclass(frozen=True)
class Bundle:
    skus: tuple
    cents: int
'''),
        ("shop/discounts.py", '''    "SHIPFREE": FreeShipping(),
}''', '''    "SHIPFREE": FreeShipping(),
    "BUNDLE": Bundle(("KB-01", "MS-03"), 2000),
}'''),
        ("shop/discounts.py", '''    else:
        off = 0
    return money.clamp(off, 0, remaining)''', '''    elif isinstance(d, Bundle):
        have = {ln.sku for ln in lines}
        off = d.cents if all(s in have for s in d.skus) else 0
    else:
        off = 0
    return money.clamp(off, 0, remaining)'''),
    ],
    "drics": [
        ("shop/discounts.drc", "//     SHIPFREE  free standard shipping (takes nothing off the goods)\n",
         "//     SHIPFREE  free standard shipping (takes nothing off the goods)\n//     BUNDLE    20.00 off an order with a Keyboard (KB-01) and a Mouse (MS-03)\n"),
        ("shop/discounts.drc", '''    FreeShipping,
}''', '''    FreeShipping,
    Bundle(Str, Str, Int), // both skus in the order: cents off
}'''),
        ("shop/discounts.drc", '''    } else if c == "SHIPFREE" {
        Some(FreeShipping)''', '''    } else if c == "SHIPFREE" {
        Some(FreeShipping)
    } else if c == "BUNDLE" {
        Some(Bundle("KB-01", "MS-03", 2000))'''),
        ("shop/discounts.drc", '''        FreeShipping => 0,
    }''', '''        FreeShipping => 0,
        Bundle(a, b, cents) => if lines.any(fn(ln) { ln.sku == a }) and lines.any(fn(ln) { ln.sku == b }) { cents } else { 0 },
    }'''),
    ],
}
