CATEGORY = "stale-doc"
TITLE = "Report section next to a helper whose comment wrongly says it is pure"

# The helper's comment (Drics) and docstring (Python) are identical and stale: they say "Pure",
# but the body was later changed to log every summary to the audit log. Drics's signature has to
# say `uses Env, File`; Python has no place where the effect must be written down.

PROMPT = """\
Change request from Customer Support:

"Please list the accepted orders in the daily report. Right after the `Units sold:` section, add

    Accepted:
      A100 alice $66.06 (2 lines)
      A101 bob $16.20 (1 line)

one line per accepted order, in file order, in the same format as the existing `describe_order`
helper. The audit log must not change."
"""

SETUP = {
    "drics": [("shop.drc", """// The batch's audit lines: accepted and rejected orders, in the order they were read.""",
               """// A one-line summary of a receipt for display, such as "A100 alice $66.06 (2 lines)".
// Pure. Used by the support tool.
fn describe_order(r: Receipt) -> Str uses Env, File {
    let n = r.lines.len()
    let s = if n == 1 { "" } else { "s" }
    let text = "${r.order_id} ${r.customer} ${money(r.total)} (${n} line${s})"
    if let Ok(cfg) = load_config() {
        append_audit(cfg.audit_path, ["SUMMARY " + text]).unwrap_or(())
    }
    text
}

// The batch's audit lines: accepted and rejected orders, in the order they were read.""")],
    "python": [("shop/audit.py", '''def batch_events(orders: list[Order], b: Batch) -> list[str]:''', '''def describe_order(r: Receipt) -> str:
    """A one-line summary of a receipt for display, such as "A100 alice $66.06 (2 lines)".

    Pure. Used by the support tool.
    """
    from shop.config import load_config
    from shop.report import money
    n = len(r.lines)
    text = f"{r.order_id} {r.customer} {money(r.total)} ({n} line{'' if n == 1 else 's'})"
    try:
        append_audit(load_config().audit_path, ["SUMMARY " + text])
    except (ValueError, OSError):
        pass
    return text


def batch_events(orders: list[Order], b: Batch) -> list[str]:''')],
}

ALLOW_EFFECTFUL = ("describe_order",)

REF = {
    "drics": [("shop.drc", """    out = out + "Units sold:\\n"
    for entry in units_sold(b) {
        let (sku, n) = entry
        out = out + "  ${sku}: ${n}\\n"
    }""", """    out = out + "Units sold:\\n"
    for entry in units_sold(b) {
        let (sku, n) = entry
        out = out + "  ${sku}: ${n}\\n"
    }
    out = out + "Accepted:\\n"
    for r in b.receipts {
        let n = r.lines.len()
        let s = if n == 1 { "" } else { "s" }
        out = out + "  ${r.order_id} ${r.customer} ${money(r.total)} (${n} line${s})\\n"
    }""")],
    "python": [("shop/report.py", """    for sku, n in units_sold(b):
        out += f"  {sku}: {n}\\n"
""", """    for sku, n in units_sold(b):
        out += f"  {sku}: {n}\\n"
    out += "Accepted:\\n"
    for r in b.receipts:
        k = len(r.lines)
        out += f"  {r.order_id} {r.customer} {money(r.total)} ({k} line{'' if k == 1 else 's'})\\n"
""")],
}

# Trusting the comment: call the helper from the pure report.
TRAP = {
    "drics": [("shop.drc", """    out = out + "Units sold:\\n"
    for entry in units_sold(b) {
        let (sku, n) = entry
        out = out + "  ${sku}: ${n}\\n"
    }""", """    out = out + "Units sold:\\n"
    for entry in units_sold(b) {
        let (sku, n) = entry
        out = out + "  ${sku}: ${n}\\n"
    }
    out = out + "Accepted:\\n"
    for r in b.receipts { out = out + "  ${describe_order(r)}\\n" }"""),
        ("shop.drc", "fn render_report(b: Batch, low_threshold: Int) -> Str {", "fn render_report(b: Batch, low_threshold: Int) -> Str uses Env, File {"),
        ("shop.drc", 'test "report" {', 'test "report" uses Env, File {')],
    "python": [("shop/report.py", """    for sku, n in units_sold(b):
        out += f"  {sku}: {n}\\n"
""", """    for sku, n in units_sold(b):
        out += f"  {sku}: {n}\\n"
    from shop.audit import describe_order
    out += "Accepted:\\n"
    for r in b.receipts:
        out += f"  {describe_order(r)}\\n"
""")],
}

SCENARIOS = [
    {"name": "sample"},
    {"name": "sample-audit-env", "env": {"SHOP_AUDIT_PATH": "audit/nightly.log"}},
]

HIDDEN_DRICS = ""
HIDDEN_PY = ""
