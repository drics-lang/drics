CATEGORY = "trace"
TITLE = "Fix a production crash seen in a recorded run"

PROMPT = """\
Incident report from Operations:

"Last night's job stopped part-way: it wrote nothing to the audit log and printed no report, so
none of the day's orders were booked."

The production run was recorded. {incident} Find the cause and fix it so that bad order data can
never stop the job: an order with bad data must be rejected as a whole, with a reason, like
every other bad order, and the rest of the batch must go through. Add a test that would have caught it.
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
J900,alice,KB-01x1;CB-02x2,SAVE10
J901,bob,ST-05x4,STICKERS
J902,carl,CB-02x1;KB-01x0,
J903,dora,BK-04x1,
"""
INCIDENT = {"data": {"orders.csv": PROD_ORDERS}}

MORE_ORDERS = """id,customer,items,codes
K950,ann,MS-03x-2,
K951,ben,MS-03x2,
K952,cat,ST-05x0,
K953,dan,KB-01x0;ZZ-99x1,
"""

SCENARIOS = [
    {"name": "production", **INCIDENT, "mask": ["J902"]},
    {"name": "sample"},
    {"name": "negative", "data": {"orders.csv": MORE_ORDERS}, "mask": ["K950", "K952", "K953"]},
]

SETUP = {
    "drics": [("shop.drc", """    for item in order.lines {
        if item.qty <= 0 { return Err("bad quantity ${item.qty} for ${item.sku}") }
        let p = match""", """    for item in order.lines {
        let p = match""")],
    "python": [("shop/checkout.py", """    for item in order.lines:
        if item.qty <= 0:
            raise ValueError(f"bad quantity {item.qty} for {item.sku}")
        p = find_product""", """    for item in order.lines:
        p = find_product""")],
}

REF = {
    "drics": [(e[0], e[2], e[1]) for e in SETUP["drics"]],
    "python": [(e[0], e[2], e[1]) for e in SETUP["python"]],
}

HIDDEN_DRICS = ""
HIDDEN_PY = ""
