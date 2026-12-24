"""Customer statements: what each customer owes after the run. Pure functions only.

A statement adds up a customer's invoices of the run. The amount due first is the first
installment of each invoice; the latest due day is the largest ``due_days`` of the invoices.
"""

from __future__ import annotations

from dataclasses import dataclass

from shop import money, text


@dataclass(frozen=True)
class Statement:
    customer_name: str
    invoices: int
    total: int
    due_first: int
    latest_day: int


def statements(invoices) -> list:
    """One statement per customer with an invoice, sorted by name."""
    by = {}
    for inv in invoices:
        s = by.get(inv.customer_name)
        if s is None:
            s = Statement(inv.customer_name, 0, 0, 0, 0)
        by[inv.customer_name] = Statement(inv.customer_name, s.invoices + 1, s.total + inv.total,
                                          s.due_first + inv.installments[0], max(s.latest_day, inv.due_days))
    return [by[name] for name in sorted(by)]


def statement_line(s: Statement, currency: str) -> str:
    """One statement, for the report."""
    word = "invoice" if s.invoices == 1 else "invoices"
    return (f"  {text.pad_right(s.customer_name, 11)}{s.invoices} {text.pad_right(word, 9)}"
            f"{text.pad_left(money.fmt_cur(s.total, currency), 14)}  first {money.fmt(s.due_first)}, "
            f"all by day {s.latest_day}")


def section(invoices, currency: str) -> list:
    """The report section."""
    sts = statements(invoices)
    out = [f"Statements: {len(sts)}"]
    out.extend(statement_line(s, currency) for s in sts)
    return out
