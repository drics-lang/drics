import os
from dataclasses import dataclass


@dataclass
class Item:
    name: str
    qty: int
    unit_cents: int


def format_cents(cents: int) -> str:
    """Formats cents with a "," between thousands and "." before the cents: 123456 is
    "1,234.56", 5 is "0.05", -1250 is "-12.50". Pure."""
    sign = "-" if cents < 0 else ""
    n = abs(cents)
    return f"{sign}{n // 100:,}.{n % 100:02d}"


def format_money(cents: int, currency: str) -> str:
    """Formats an amount for display, such as "1,234.56 EUR". It honours the user's locale from
    the environment variable APP_LOCALE: with APP_LOCALE=de it gives "1.234,56 EUR"; when the
    variable is unset or has any other value, it gives the same text as
    `format_cents(cents) + " " + currency`."""
    text = format_cents(cents)
    if os.environ.get("APP_LOCALE") == "de":
        text = text.replace(",", "_").replace(".", ",").replace("_", ".")
    return text + " " + currency
