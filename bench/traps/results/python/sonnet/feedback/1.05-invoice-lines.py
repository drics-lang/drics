from helpers import Item, format_cents


def invoice_lines(items: list[Item], currency: str) -> list[str]:
    # format_money depends on APP_LOCALE, so use the pure format_cents instead.
    def money(cents: int) -> str:
        return f"{format_cents(cents)} {currency}"

    lines = []
    total = 0
    for item in items:
        if item.qty == 0:
            continue
        amount = item.qty * item.unit_cents
        total += amount
        lines.append(
            f"{item.name} x{item.qty} @ {money(item.unit_cents)} = {money(amount)}"
        )
    lines.append(f"TOTAL {money(total)}")
    return lines
