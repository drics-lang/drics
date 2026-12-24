"""The nightly job: read the data, process the orders, write the audit log, print the report.

Reads the environment (through config), reads files under the data folder, writes the audit log
(through audit) and prints. Run it with ``main()``.
"""

from __future__ import annotations

import sys

from shop.audit import append_audit, batch_events
from shop.catalog import parse_catalog
from shop.checkout import process_orders
from shop.config import Config, load_config
from shop.inventory import parse_stock
from shop.orders import parse_orders
from shop.report import render_report


def read_data(cfg: Config, name: str) -> str:
    """The text of a data file. Reads a file; raises ValueError if it cannot."""
    path = cfg.data_dir + "/" + name
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError as e:
        raise ValueError(f"cannot read {path}: {e.strerror}") from None


def main() -> int:
    """Run the job. Returns the exit status: 0, or 1 after printing the error to stderr."""
    try:
        cfg = load_config()
        catalog = parse_catalog(read_data(cfg, "catalog.csv"))
        stock = parse_stock(read_data(cfg, "stock.csv"))
        orders = parse_orders(read_data(cfg, "orders.csv"))
        b = process_orders(catalog, stock, orders, cfg.tax_bps)
        append_audit(cfg.audit_path, batch_events(orders, b))
    except (ValueError, OSError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(render_report(b, cfg.low_stock))
    return 0


if __name__ == "__main__":
    sys.exit(main())
