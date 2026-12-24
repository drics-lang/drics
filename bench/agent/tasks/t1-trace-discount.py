CATEGORY = "trace"
TITLE = "Fix a wrong discount seen in a recorded production run"

PROMPT = """\
Bug report from Finance:

"Last night's revenue was too low. Order G701 (bob) got a discount it should not have had: he
bought one USB cable and two keyboards with the code CABLES, which is buy 2 cables, get 1 free.
Other orders may be affected too."

The production run was recorded. {incident} Find the cause, fix it, and add a test that would
have caught it.
"""
PROMPT_VARS = {
    "drics": {"incident": "incident/trace.json is the `drics run shop.drc --record` trace of that run "
                          "(every effect call with its arguments and result), and incident/stderr.txt is "
                          "what the run printed to stderr. `drics replay shop.drc incident/trace.json` runs "
                          "it again without touching anything."},
    "python": {"incident": "incident/run-log.jsonl is a log of that run (every environment variable read, "
                           "every file read and written with its contents, and everything printed), and "
                           "incident/stderr.txt is what the run printed to stderr."},
}

PROD_ORDERS = """id,customer,items,codes
G700,alice,ST-05x8,STICKERS
G701,bob,CB-02x1;KB-01x2,CABLES
G702,carol,CB-02x3,CABLES
G703,dave,MS-03x1;ST-05x3,STICKERS
G704,erin,BK-04x1,SAVE10
"""
PROD_STOCK = """sku,qty
KB-01,12
MS-03,8
CB-02,30
ST-05,60
BK-04,4
FS-00,100
"""
INCIDENT = {"data": {"orders.csv": PROD_ORDERS, "stock.csv": PROD_STOCK}, "env": {"SHOP_TAX_BPS": "725"}}

MORE_ORDERS = """id,customer,items,codes
H800,ann,CB-02x5;MS-03x1,CABLES
H801,ben,ST-05x7;FS-00x5;KB-01x1,STICKERS;SAVE10
H802,cat,KB-01x5;CB-02x1,CABLES
H803,dan,CB-02x6;ST-05x8,CABLES;STICKERS
"""

SCENARIOS = [
    {"name": "production", **INCIDENT},
    {"name": "sample"},
    {"name": "more", "data": {"orders.csv": MORE_ORDERS, "stock.csv": PROD_STOCK}},
]

SETUP = {
    "drics": [("shop.drc", """        BuyXGetY(sku, x, y) => {
            let mut free = 0
            for l in lines {
                if l.sku == sku { free += l.qty / (x + y) * y * l.unit }
            }
            free
        },""", """        BuyXGetY(sku, x, y) => {
            let mut units = 0
            let mut unit = 0
            for l in lines {
                units += l.qty
                if l.sku == sku { unit = l.unit }
            }
            units / (x + y) * y * unit
        },""")],
    "python": [("shop/discounts.py", """        case BuyXGetY(sku, x, y):
            off = 0
            for l in lines:
                if l.sku == sku:
                    off += l.qty // (x + y) * y * l.unit""", """        case BuyXGetY(sku, x, y):
            units = 0
            unit = 0
            for l in lines:
                units += l.qty
                if l.sku == sku:
                    unit = l.unit
            off = units // (x + y) * y * unit""")],
}

REF = {
    "drics": [(e[0], e[2], e[1]) for e in SETUP["drics"]],
    "python": [(e[0], e[2], e[1]) for e in SETUP["python"]],
}

HIDDEN_DRICS = ""
HIDDEN_PY = ""
