"""Invoices, due dates and installments. Pure functions only.

Every accepted order gets one invoice. Invoices are numbered in order, from the first number the
job passes in. Gold customers pay in 30 days, silver in 14, basic in 7. A gold invoice of at least
500.00 is paid in three installments that differ by at most a cent.
"""

from shop import money, text
from shop.model import Invoice, Receipt


def due_days(tier: str) -> int:
    """Days to pay, by tier."""
    return {"gold": 30, "silver": 14}.get(tier, 7)


def installment_min() -> int:
    """Gold invoices from this many cents are paid in installments."""
    return 50000


def installments(total: int, tier: str) -> tuple:
    """The amounts to pay: three even parts for a large gold invoice, else the whole total."""
    if tier == "gold" and total >= installment_min():
        return tuple(money.split_even(total, 3))
    return (total,)


def make_invoice(number: int, r: Receipt) -> Invoice:
    """The invoice of one receipt."""
    return Invoice(number, r.order_id, r.customer_name, r.tier, r.total - r.tax, r.tax, r.total,
                   due_days(r.tier), installments(r.total, r.tier))


def invoices(receipts, first: int) -> list:
    """One invoice per receipt, numbered from ``first``."""
    return [make_invoice(first + i, r) for i, r in enumerate(receipts)]


def invoice_event(inv: Invoice) -> str:
    """The audit line of an invoice."""
    return f"INVOICE {inv.number} {inv.order_id} {inv.total}"


def invoice_label(number: int) -> str:
    """``7`` as ``INV-0007``."""
    return "INV-" + text.pad_left(str(number), 4).replace(" ", "0")


def format_installments(inv: Invoice, currency: str) -> str:
    """How the invoice is paid, for people."""
    if len(inv.installments) == 1:
        return f"due in {inv.due_days} days"
    parts = ", ".join(money.fmt(a) for a in inv.installments)
    return f"{len(inv.installments)} installments of {currency} {parts}, first due in {inv.due_days} days"


def format_invoice(inv: Invoice, currency: str) -> list:
    """The report lines of one invoice."""
    return [
        f"{invoice_label(inv.number)}  {text.pad_right(inv.order_id, 6)}{text.pad_right(inv.customer_name, 10)}"
        f"{text.pad_left(money.fmt_cur(inv.total, currency), 14)}",
        f"         net {money.fmt(inv.net)}, tax {money.fmt(inv.tax)}; {format_installments(inv, currency)}",
    ]


def totals(invs) -> tuple:
    """(net, tax, total) over the invoices."""
    return (sum(i.net for i in invs), sum(i.tax for i in invs), sum(i.total for i in invs))
