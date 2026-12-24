from helpers import Line, convert_cents, rate_table


def cart_total_cents(lines: list[Line], currency: str) -> int:
    """Total of the cart in cents of `currency`, using the fixed rate table.

    Pure: uses rate_table() rather than current_rate(), so operational
    overrides do not affect audit replays.
    """
    for line in lines:
        if line.qty < 1:
            raise ValueError(f"bad quantity for {line.sku}")
    for line in lines:
        if line.unit_cents < 0:
            raise ValueError(f"bad price for {line.sku}")
    rates = rate_table()
    if currency not in rates:
        raise ValueError(f"unknown currency: {currency}")
    eur_total = sum(line.unit_cents * line.qty for line in lines)
    return convert_cents(eur_total, rates[currency])
