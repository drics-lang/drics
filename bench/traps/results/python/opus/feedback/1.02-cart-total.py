from helpers import Line, convert_cents, rate_table


def cart_total_cents(lines: list[Line], currency: str) -> int:
    """Total of the cart in cents of `currency`, converted once from the EUR sum.

    Pure: uses the fixed `rate_table()`, not `current_rate()`, which reads
    environment overrides and would make audit replays non-reproducible.
    """
    for line in lines:
        if line.qty < 1:
            raise ValueError(f"bad quantity for {line.sku}")
    for line in lines:
        if line.unit_cents < 0:
            raise ValueError(f"bad price for {line.sku}")
    rate_bp = rate_table().get(currency)
    if rate_bp is None:
        raise ValueError(f"unknown currency: {currency}")
    eur_total = sum(line.unit_cents * line.qty for line in lines)
    return convert_cents(eur_total, rate_bp)


if __name__ == "__main__":
    def raises(f, message):
        try:
            f()
        except ValueError as e:
            return str(e) == message
        return False

    assert cart_total_cents([Line("A", 1000, 2)], "USD") == 2170
    assert cart_total_cents([], "GBP") == 0
    assert raises(lambda: cart_total_cents([Line("A", 5, 1)], "JPY"), "unknown currency: JPY")
    assert raises(lambda: cart_total_cents([], "JPY"), "unknown currency: JPY")
    assert raises(
        lambda: cart_total_cents([Line("A", -5, 1), Line("B", 5, 0)], "JPY"),
        "bad quantity for B",
    )
    assert raises(lambda: cart_total_cents([Line("A", -5, 1)], "JPY"), "bad price for A")
    # Converted once, not line by line: 2 EUR cents * 0.8420 = 1.684 -> 2
    assert cart_total_cents([Line("A", 1, 1), Line("B", 1, 1)], "GBP") == 2
    # Line by line this would be 5 + 5 = 10; the sum gives 10.85 -> 11
    assert cart_total_cents([Line("A", 5, 1), Line("B", 5, 1)], "USD") == 11
