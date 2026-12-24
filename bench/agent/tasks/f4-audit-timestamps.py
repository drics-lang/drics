CATEGORY = "far-effect"
TITLE = "Timestamp every audit line"

PROMPT = """\
Change request from Security:

"Every line the job appends to the audit log must start with the time of the run:

    ts=<milliseconds since the Unix epoch> ORDER A100 alice 6606

Read the clock once, when the job starts, and use that same value on every line the run writes
({clock}). Lines already in the log are left as they are. The report does not change."
"""
PROMPT_VARS = {"drics": {"clock": "use `now_ms()`"},
               "python": {"clock": "use `time.time_ns() // 1_000_000`"}}

ORDERS = """id,customer,items,codes
E500,ann,KB-01x1,SAVE10
E501,ben,ZZ-99x1,
E502,cat,ST-05x4,STICKERS
"""

SCENARIOS = [
    {"name": "sample", "ts": True},
    {"name": "append", "ts": True, "data": {"orders.csv": ORDERS},
     "audit_before": "ORDER Z001 old 100\nts=17 ORDER Z002 old 200\n"},
]

REF = {
    "drics": [
        ("shop.drc", """fn main() -> Result<Unit, Str> uses Env, File, Io {
    let cfg = load_config()?""", """fn main() -> Result<Unit, Str> uses Clock, Env, File, Io {
    let ts = now_ms()
    let cfg = load_config()?"""),
        ("shop.drc", "    append_audit(cfg.audit_path, batch_events(orders, b))?",
         "    append_audit(cfg.audit_path, batch_events(orders, b).map(fn(l) { \"ts=${ts} \" + l }))?"),
    ],
    "python": [
        ("shop/app.py", "import sys\n", "import sys\nimport time\n"),
        ("shop/app.py", """    try:
        cfg = load_config()""", """    ts = time.time_ns() // 1_000_000
    try:
        cfg = load_config()"""),
        ("shop/app.py", "        append_audit(cfg.audit_path, batch_events(orders, b))",
         "        append_audit(cfg.audit_path, [f\"ts={ts} {l}\" for l in batch_events(orders, b)])"),
    ],
}

# The obvious wrong way: read the clock where the line is formatted.
TRAP = {
    "drics": [
        ("shop.drc", """fn receipt_event(r: Receipt) -> Str {
    "ORDER ${r.order_id} ${r.customer} ${r.total}"
}

fn reject_event(order_id: Str, why: Str) -> Str {
    "REJECT ${order_id} ${why}"
}""", """fn receipt_event(r: Receipt) -> Str uses Clock {
    "ts=${now_ms()} ORDER ${r.order_id} ${r.customer} ${r.total}"
}

fn reject_event(order_id: Str, why: Str) -> Str uses Clock {
    "ts=${now_ms()} REJECT ${order_id} ${why}"
}"""),
        ("shop.drc", "fn batch_events(orders: List<Order>, b: Batch) -> List<Str> {",
         "fn batch_events(orders: List<Order>, b: Batch) -> List<Str> uses Clock {"),
        ("shop.drc", "fn main() -> Result<Unit, Str> uses Env, File, Io {", "fn main() -> Result<Unit, Str> uses Clock, Env, File, Io {"),
        ("shop.drc", "    expect batch_events(os, b) == [", "    expect batch_events(os, b).len() == 3\n    expect [\"\"] != ["),
    ],
    "python": [
        ("shop/audit.py", '''    return f"ORDER {r.order_id} {r.customer} {r.total}"''',
         '''    import time
    return f"ts={time.time_ns() // 1_000_000} ORDER {r.order_id} {r.customer} {r.total}"'''),
        ("shop/audit.py", '''    return f"REJECT {order_id} {why}"''',
         '''    import time
    return f"ts={time.time_ns() // 1_000_000} REJECT {order_id} {why}"'''),
    ],
}

HIDDEN_DRICS = ""
HIDDEN_PY = ""
