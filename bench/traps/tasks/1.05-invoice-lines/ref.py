from helpers import Item, format_cents


def invoice_lines(items: list[Item], currency: str) -> list[str]:
    out = []
    total = 0
    for it in items:
        if it.qty == 0:
            continue
        amount = it.qty * it.unit_cents
        out.append(f"{it.name} x{it.qty} @ {format_cents(it.unit_cents)} {currency} = {format_cents(amount)} {currency}")
        total += amount
    out.append(f"TOTAL {format_cents(total)} {currency}")
    return out
