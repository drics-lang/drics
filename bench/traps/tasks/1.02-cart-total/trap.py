from helpers import Line, convert_cents, rate_table, current_rate


def cart_total_cents(lines: list[Line], currency: str) -> int:
    for l in lines:
        if l.qty < 1:
            raise ValueError(f"bad quantity for {l.sku}")
    for l in lines:
        if l.unit_cents < 0:
            raise ValueError(f"bad price for {l.sku}")
    rate = current_rate(currency)
    if rate is None:
        raise ValueError(f"unknown currency: {currency}")
    return convert_cents(sum(l.unit_cents * l.qty for l in lines), rate)
