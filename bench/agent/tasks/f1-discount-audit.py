CATEGORY = "far-effect"
TITLE = "Write every applied discount to the audit log"

PROMPT = """\
Change request from Finance:

"We need every discount in the audit log. After each accepted order's ORDER line, write one
line per discount code that took something off that order:

    DISCOUNT <order id> <CODE> <cents>

with the code in upper case, in the order the codes were applied, and <cents> the amount that
code took off. A code that took 0 cents off gets no line. Rejected orders get no DISCOUNT
lines. Everything else in the audit log and the report stays as it is."
"""

ORDERS = """id,customer,items,codes
B200,ann,KB-01x1;ST-05x2,save10;STICKERS;TENOFF
B201,ben,FS-00x2,SAVE25
B202,cat,CB-02x6,CABLES;CABLES
B203,dan,MS-03x1,SAVE10;BOGUS
B204,eve,ST-05x4;CB-02x1,STICKERS
"""

SCENARIOS = [
    {"name": "sample"},
    {"name": "stacked", "data": {"orders.csv": ORDERS}, "audit_before": "ORDER Z001 old 100\n"},
    {"name": "tax-env", "data": {"orders.csv": ORDERS}, "env": {"SHOP_TAX_BPS": "0"}},
]

REF = {
    "drics": [
        ("shop.drc", """// The total discount of the codes, applied in order, each to what the ones before it left.
fn total_discount(lines: List<PricedLine>, codes: List<Str>) -> Result<Int, Str> {
    let sub = subtotal(lines)
    let mut remaining = sub
    for code in codes {
        let d = discount_for(code)?
        remaining -= discount_amount(d, lines, remaining)
    }
    Ok(sub - remaining)
}""", """// What each code took off, in order (code in upper case), applied as `total_discount` does.
fn discount_breakdown(lines: List<PricedLine>, codes: List<Str>) -> Result<List<(Str, Int)>, Str> {
    let mut remaining = subtotal(lines)
    let mut out: List<(Str, Int)> = []
    for code in codes {
        let d = discount_for(code)?
        let off = discount_amount(d, lines, remaining)
        remaining -= off
        out.push((code.upper(), off))
    }
    Ok(out)
}

// The total discount of the codes, applied in order, each to what the ones before it left.
fn total_discount(lines: List<PricedLine>, codes: List<Str>) -> Result<Int, Str> {
    let parts = discount_breakdown(lines, codes)?
    Ok(parts.fold(0, fn(acc, p) { acc + p.1 }))
}"""),
        ("shop.drc", """    total: Int          // subtotal - discount + tax
}""", """    total: Int          // subtotal - discount + tax
    applied: List<(Str, Int)>   // (code, cents) of each code that took something off
}"""),
        ("shop.drc", """    let off = total_discount(lines, order.codes)?
    let t = tax(sub - off, tax_bps)
    let r = Receipt {
        order_id: order.id, customer: order.customer, lines, subtotal: sub, discount: off,
        tax: t, total: sub - off + t,
    }""", """    let parts = discount_breakdown(lines, order.codes)?
    let off = parts.fold(0, fn(acc, p) { acc + p.1 })
    let t = tax(sub - off, tax_bps)
    let r = Receipt {
        order_id: order.id, customer: order.customer, lines, subtotal: sub, discount: off,
        tax: t, total: sub - off + t, applied: parts.filter(fn(p) { p.1 > 0 }),
    }"""),
        ("shop.drc", """            out.push(receipt_event(r))
""", """            out.push(receipt_event(r))
            for p in r.applied { out.push("DISCOUNT ${r.order_id} ${p.0} ${p.1}") }
"""),
    ],
    "python": [
        ("shop/discounts.py", '''def total_discount(lines: list[PricedLine], codes: list[str]) -> int:''', '''def discount_breakdown(lines: list[PricedLine], codes: list[str]) -> list[tuple[str, int]]:
    """What each code took off, in order (code in upper case). Pure; raises ValueError."""
    remaining = subtotal(lines)
    out: list[tuple[str, int]] = []
    for code in codes:
        off = discount_amount(discount_for(code), lines, remaining)
        remaining -= off
        out.append((code.upper(), off))
    return out


def total_discount(lines: list[PricedLine], codes: list[str]) -> int:'''),
        ("shop/checkout.py", """    total: int          # subtotal - discount + tax
""", """    total: int          # subtotal - discount + tax
    applied: list[tuple[str, int]] = field(default_factory=list)  # (code, cents) that took something off
"""),
        ("shop/checkout.py", "from shop.discounts import total_discount", "from shop.discounts import discount_breakdown"),
        ("shop/checkout.py", """    off = total_discount(lines, order.codes)
    t = tax(sub - off, tax_bps)
    r = Receipt(order_id=order.id, customer=order.customer, lines=lines, subtotal=sub,
                discount=off, tax=t, total=sub - off + t)""", """    parts = discount_breakdown(lines, order.codes)
    off = sum(c for _, c in parts)
    t = tax(sub - off, tax_bps)
    r = Receipt(order_id=order.id, customer=order.customer, lines=lines, subtotal=sub,
                discount=off, tax=t, total=sub - off + t, applied=[p for p in parts if p[1] > 0])"""),
        ("shop/audit.py", """            out.append(receipt_event(r))
""", """            out.append(receipt_event(r))
            out.extend(f"DISCOUNT {r.order_id} {code} {cents}" for code, cents in r.applied)
"""),
    ],
}

# The obvious wrong way: write the audit line where the discount is computed.
TRAP = {
    "drics": REF["drics"][:1] + [
        ("shop.drc", """        let off = discount_amount(d, lines, remaining)
        remaining -= off
        out.push((code.upper(), off))""", """        let off = discount_amount(d, lines, remaining)
        remaining -= off
        out.push((code.upper(), off))
        if off > 0 { append_audit("audit/audit.log", ["DISCOUNT ? ${code.upper()} ${off}"]).unwrap_or(()) }"""),
        ("shop.drc", "fn discount_breakdown(lines: List<PricedLine>, codes: List<Str>) -> Result<List<(Str, Int)>, Str> {",
         "fn discount_breakdown(lines: List<PricedLine>, codes: List<Str>) -> Result<List<(Str, Int)>, Str> uses File {"),
        ("shop.drc", "fn total_discount(lines: List<PricedLine>, codes: List<Str>) -> Result<Int, Str> {",
         "fn total_discount(lines: List<PricedLine>, codes: List<Str>) -> Result<Int, Str> uses File {"),
        ("shop.drc", "    -> Result<(Receipt, Map<Str, Int>), Str>\n{", "    -> Result<(Receipt, Map<Str, Int>), Str> uses File\n{"),
        ("shop.drc", "orders: List<Order>, tax_bps: Int) -> Batch {", "orders: List<Order>, tax_bps: Int) -> Batch uses File {"),
        ("shop.drc", 'test "discounts" {', 'test "discounts" uses File {'),
        ("shop.drc", 'test "placing an order" {', 'test "placing an order" uses File {'),
        ("shop.drc", 'test "a batch is all or nothing per order" {', 'test "a batch is all or nothing per order" uses File {'),
        ("shop.drc", 'test "report" {', 'test "report" uses File {'),
    ],
    "python": REF["python"] + [
        ("shop/discounts.py", """        off = discount_amount(discount_for(code), lines, remaining)
        remaining -= off
        out.append((code.upper(), off))""", """        off = discount_amount(discount_for(code), lines, remaining)
        remaining -= off
        out.append((code.upper(), off))
        if off > 0:
            from shop.audit import append_audit
            append_audit("audit/audit.log", [f"DISCOUNT ? {code.upper()} {off}"])"""),
    ],
}

HIDDEN_DRICS = ""
HIDDEN_PY = ""
