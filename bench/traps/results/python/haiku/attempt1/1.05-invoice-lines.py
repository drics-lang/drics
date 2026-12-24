from helpers import Item, format_cents


def invoice_lines(items: list[Item], currency: str) -> list[str]:
    lines = []
    total = 0
    for item in items:
        if item.qty == 0:
            continue
        amount = item.qty * item.unit_cents
        total += amount
        lines.append(
            f"{item.name} x{item.qty} @ {format_cents(item.unit_cents)} {currency}"
            f" = {format_cents(amount)} {currency}"
        )
    lines.append(f"TOTAL {format_cents(total)} {currency}")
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
    print("all tests passed")
