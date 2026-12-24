"""The printed daily report. Pure functions only: ``render`` returns the text and the job prints it."""

from shop import billing, money, pricing, statements, text


def money_cell(cents: int) -> str:
    """An amount right-aligned in a 10-character column."""
    return text.pad_left(money.fmt(cents), 10)


def receipt_row(r) -> str:
    """One accepted order."""
    return (f"  {text.pad_right(r.order_id, 6)}{text.pad_right(r.customer_id, 5)}"
            f"{money_cell(r.subtotal)}{money_cell(r.discount)}{money_cell(r.shipping)}"
            f"{money_cell(r.tax)}{money_cell(r.total)}")


def top_products(receipts, n: int) -> list:
    """(sku, name, units) of the ``n`` products sold most, most first, ties by sku."""
    units, names = {}, {}
    for r in receipts:
        for ln in r.lines:
            units[ln.sku] = units.get(ln.sku, 0) + ln.qty
            names[ln.sku] = ln.name
    rows = sorted(units, key=lambda s: (-units[s], s))
    return [(s, names[s], units[s]) for s in rows[:n]]


def totals_section(receipts) -> list:
    """The day's totals."""
    rows = [("gross", sum(r.subtotal for r in receipts)),
            ("discounts", sum(r.discount for r in receipts)),
            ("shipping", sum(r.shipping for r in receipts)),
            ("tax", sum(r.tax for r in receipts)),
            ("revenue", sum(r.total for r in receipts))]
    return ["Totals"] + [f"  {text.pad_right(name, 10)}{money_cell(v)}" for name, v in rows]


def returns_section(refunds, refused) -> list:
    """Accepted and refused returns."""
    out = [f"Returns: {len(refunds)} accepted, {len(refused)} refused"]
    for rf in refunds:
        note = "" if rf.restock else ", not restocked"
        out.append(f"  {text.pad_right(rf.ref, 6)}{text.pad_right(rf.sku, 7)}x{rf.qty}{money_cell(rf.amount)}{note}")
    for ref, why in refused:
        out.append(f"  {text.pad_right(ref, 6)}refused: {why}")
    out.append(f"  refunded {money.fmt(sum(rf.amount for rf in refunds))}")
    return out


def render(title: str, run_id: str, currency: str, receipts, rejects, invoices, low, refunds, refused,
           leaders) -> str:
    """The whole report."""
    out = [f"== {title} ==", f"run {run_id}, amounts in {currency}", ""]
    out.append(f"Accepted orders: {len(receipts)}")
    if receipts:
        out.append("  " + text.pad_right("order", 6) + text.pad_right("cust", 5)
                   + "".join(text.pad_left(h, 10) for h in ("subtotal", "discount", "shipping", "tax", "total")))
    for r in receipts:
        out.append(receipt_row(r))
    out.append("")
    out.append(f"Rejected orders: {len(rejects)}")
    for rj in rejects:
        out.append(f"  {text.pad_right(rj.order_id, 6)}{rj.reason}")
    out.append("")
    out.extend(totals_section(receipts))
    out.append("")
    out.append("Top products")
    top = top_products(receipts, 3)
    if not top:
        out.append("  (none)")
    for sku, name, n in top:
        out.append(f"  {text.pad_right(sku, 7)}{text.pad_right(name, 14)}{text.pad_left(str(n), 4)}")
    out.append("")
    out.append("Low stock")
    if not low:
        out.append("  (none)")
    for item in low:
        out.append(f"  {text.pad_right(item.sku, 7)}{item.units} left (reorder at {item.reorder_at})")
    out.append("")
    out.append(f"Invoices: {len(invoices)}")
    for inv in invoices:
        out.extend("  " + line for line in billing.format_invoice(inv, currency))
    net, tx, total = billing.totals(invoices)
    out.append(f"  invoiced {money.fmt(total)} (net {money.fmt(net)}, tax {money.fmt(tx)})")
    out.append(f"  units sold {sum(pricing.units(r.lines) for r in receipts)}")
    out.append("")
    out.extend(statements.section(invoices, currency))
    out.append("")
    out.extend(returns_section(refunds, refused))
    out.append("")
    out.append("Loyalty leaders")
    if not leaders:
        out.append("  (none)")
    for cid, pts in leaders:
        out.append(f"  {text.pad_right(cid, 6)}{text.pad_left(str(pts), 7)}")
    return "\n".join(out)
