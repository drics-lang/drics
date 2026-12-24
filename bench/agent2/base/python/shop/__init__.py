"""The order, inventory and billing service: a nightly batch job.

It reads the catalog, the customers, the stock, the tax rates, the shipping zones and the day's
orders from the data folder, prices each order (tier prices, bulk breaks, discount codes,
shipping, tax per tax class), reserves stock all-or-nothing, writes one audit line per order and
per invoice, numbers the invoices and prints a daily report.

Modules (the entry point is ``shop.app.main``):

    model      the records the other modules share, and the two error types
    money      cents: rounding by basis points, formatting, even splits
    text       CSV lines, fields, whole numbers, padding, checksums
    catalog    products and customers
    inventory  stock levels, all-or-nothing reservation, low stock
    orders     the day's orders
    pricing    tier prices, bulk breaks, priced lines
    discounts  discount codes
    tax        tax rates and the tax of an order
    shipping   shipping zones and costs
    checkout   one order, from parsed data to a receipt
    billing    invoices, due dates, installments
    report     the printed daily report
    config     the job's settings, from SHOP_* environment variables
    settings   single settings by name, with defaults
    store      reading the data files and the cache files
    audit      appending lines to the audit log
    journal    audit lines with a kind
    activity   audit lines written to the configured audit log
    app        the job itself

The effect budget of every module is in CONTRIBUTING.md. Read it before changing a module.
"""
