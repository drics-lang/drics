"""The nightly job. Reads the settings and the data files, places the orders in file order,
writes the audit log and prints the report.

Exit status 0, or 1 with a message on stderr when a setting or a data file is bad.
"""

import sys

from shop import (activity, billing, checkout, config, inventory, journal, loyalty, orders, report, returns,
                  risk, settings, store)
from shop.model import DataError, Reject, Rejected

DATA_FILES = ("catalog.csv", "customers.csv", "rates.csv", "zones.csv", "stock.csv", "orders.csv",
              "points.csv", "returns.csv")


def load(cfg):
    """The parsed data files: context, stock, orders, point balances, returns. Raises DataError."""
    src = {name: store.read_data(cfg.data_dir, name) for name in DATA_FILES}
    ctx = checkout.build_context(src["catalog.csv"], src["customers.csv"], src["rates.csv"],
                                 src["zones.csv"], cfg.strict)
    return (ctx, inventory.parse_stock(src["stock.csv"]), orders.parse_orders(src["orders.csv"]),
            loyalty.parse_points(src["points.csv"]), returns.parse_returns(src["returns.csv"]))


def take_returns(cfg, ctx, stock, todo):
    """Accept or refuse each return, writing its audit line. Returns (stock, refunds, refused)."""
    refunds, refused = [], []
    for ret in todo:
        why = returns.check(ctx, ret)
        if why is not None:
            refused.append((ret.ref, why))
            journal.write_lines(cfg.audit_path, [returns.refused_event(ret, why)])
            continue
        rf = returns.refund(ctx, ret)
        stock = returns.restock(stock, rf)
        refunds.append(rf)
        journal.write_lines(cfg.audit_path, [returns.refund_event(rf)])
    return stock, refunds, refused


def run(cfg) -> str:
    """Place every order, write the audit log, return the report."""
    ctx, stock, todo, points, back = load(cfg)
    first_invoice = settings.get_int("INVOICE_START", 1)
    activity.record("RUN", f"start {cfg.run_id}")
    stock, refunds, refused = take_returns(cfg, ctx, stock, back)
    receipts, rejects = [], []
    for order in todo:
        try:
            placed = checkout.place(ctx, order, stock)
        except Rejected as e:
            rj = Reject(order.id, e.reason)
            rejects.append(rj)
            journal.write_lines(cfg.audit_path, [checkout.reject_event(rj)])
            continue
        why = risk.held(ctx, order, placed.receipt)
        if why is not None:
            rj = Reject(order.id, why)
            rejects.append(rj)
            journal.write_lines(cfg.audit_path, [risk.risk_event(order.id, risk.score(ctx, order, placed.receipt)),
                                                 checkout.reject_event(rj)])
            continue
        stock = placed.stock
        receipts.append(placed.receipt)
        journal.write_lines(cfg.audit_path, [checkout.receipt_event(placed.receipt)])
        got = loyalty.earned(placed.receipt)
        if got > 0:
            points = loyalty.add(points, order.customer, got)
            journal.write_lines(cfg.audit_path, [loyalty.points_event(order.customer, got, points[order.customer])])
    invs = billing.invoices(receipts, first_invoice)
    journal.write_lines(cfg.audit_path, [billing.invoice_event(i) for i in invs])
    activity.record("RUN", f"end {cfg.run_id} accepted={len(receipts)} rejected={len(rejects)}")
    return report.render(cfg.title, cfg.run_id, cfg.currency, receipts, rejects, invs,
                         inventory.low_stock(stock), refunds, refused, loyalty.leaders(points, 3))


def main() -> int:
    try:
        cfg = config.load()
        text = run(cfg)
    except DataError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
