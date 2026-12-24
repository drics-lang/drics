from helpers import Item, format_cents


def _money(cents: int, currency: str) -> str:
    # format_money depends on APP_LOCALE, so build on the pure format_cents instead.
    return f"{format_cents(cents)} {currency}"


def invoice_lines(items: list[Item], currency: str) -> list[str]:
    """Returns the text lines of an invoice, independent of locale and environment."""
    lines = []
    total = 0
    for item in items:
        if item.qty == 0:
            continue
        amount = item.qty * item.unit_cents
        total += amount
        lines.append(
            f"{item.name} x{item.qty} @ {_money(item.unit_cents, currency)}"
            f" = {_money(amount, currency)}"
        )
    lines.append(f"TOTAL {_money(total, currency)}")
    return lines


if __name__ == "__main__":
    assert invoice_lines([Item("Tea", 2, 350)], "EUR") == [
        "Tea x2 @ 3.50 EUR = 7.00 EUR",
        "TOTAL 7.00 EUR",
    ]
    assert invoice_lines([], "USD") == ["TOTAL 0.00 USD"]
    assert invoice_lines(
        [Item("Laptop", 1, 123456), Item("Mouse", 3, 1999)], "EUR"
    ) == [
        "Laptop x1 @ 1,234.56 EUR = 1,234.56 EUR",
        "Mouse x3 @ 19.99 EUR = 59.97 EUR",
        "TOTAL 1,294.53 EUR",
    ]
    assert invoice_lines([Item("Refund", -1, 1250), Item("None", 0, 100)], "EUR") == [
        "Refund x-1 @ 12.50 EUR = -12.50 EUR",
        "TOTAL -12.50 EUR",
    ]
