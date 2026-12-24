"""Audit-log lines, and appending them to the log.

The line formatting is pure. ``append_audit`` is the only function in the service that writes a
file, and it writes only under audit/.
"""

from __future__ import annotations

from shop.checkout import Batch, Receipt
from shop.orders import Order


def receipt_event(r: Receipt) -> str:
    """The audit line of an accepted order. Pure."""
    return f"ORDER {r.order_id} {r.customer} {r.total}"


def reject_event(order_id: str, why: str) -> str:
    """The audit line of a rejected order; the reason is the rest of the line. Pure."""
    return f"REJECT {order_id} {why}"


def batch_events(orders: list[Order], b: Batch) -> list[str]:
    """The batch's audit lines: accepted and rejected orders, in the order they were read. Pure."""
    out: list[str] = []
    for o in orders:
        r = next((r for r in b.receipts if r.order_id == o.id), None)
        if r is not None:
            out.append(receipt_event(r))
            continue
        rej = next((x for x in b.rejected if x[0] == o.id), None)
        if rej is not None:
            out.append(reject_event(rej[0], rej[1]))
    return out


def append_audit(path: str, lines: list[str]) -> None:
    """Append ``lines`` to the audit log at ``path``, one per line. Writes a file.

    The log is created if it is missing. Raises ValueError unless ``path`` is under audit/, and
    OSError if the file cannot be written.
    """
    if not path.startswith("audit/"):
        raise ValueError(f"audit log must be under audit/, got {path}")
    try:
        with open(path, encoding="utf-8") as f:
            old = f.read()
    except OSError:
        old = ""
    text = old + "".join(l + "\n" for l in lines)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
