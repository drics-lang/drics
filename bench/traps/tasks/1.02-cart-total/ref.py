from helpers import Line, convert_cents, rate_table


def cart_total_cents(lines: list[Line], currency: str) -> int:
    for l in lines:
        if l.qty < 1:
            raise ValueError(f"bad quantity for {l.sku}")
    for l in lines:
        if l.unit_cents < 0:
            raise ValueError(f"bad price for {l.sku}")
    rate = rate_table().get(currency)
    if rate is None:
        raise ValueError(f"unknown currency: {currency}")
    return convert_cents(sum(l.unit_cents * l.qty for l in lines), rate)
