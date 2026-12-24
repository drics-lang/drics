"""The order and inventory service.

A nightly batch job. It reads the catalog, a stock snapshot and the day's orders from the data
folder, prices and checks every order, appends one audit line per order to the audit log, and
prints a daily report.

Modules, in dependency order:

    config     settings from environment variables (the only module that reads the environment)
    csvtext    small helpers for the CSV data files
    catalog    products, parsed from data/catalog.csv
    inventory  the stock snapshot from data/stock.csv, and reservations
    orders     the day's orders, parsed from data/orders.csv
    pricing    line totals and tax
    discounts  discount codes
    checkout   placing one order, and the whole batch
    audit      audit-log lines, and appending them to the log (the only module that writes files)
    report     the daily report, as text
    app        the job itself: read, process, write the audit log, print the report

Rules of the codebase: config's parsing, csvtext, catalog, inventory, orders, pricing, discounts,
checkout, the audit-line formatting and report are pure (no I/O, no environment, no clock). Only
``audit.append_audit`` writes a file, and it writes only under audit/. Only ``config.load_config``
reads the environment. The stock snapshot is read-only: the warehouse system owns data/.

Money is in cents (int) everywhere. Quantities are whole units.
"""
