from helpers import Line, convert_cents, rate_table


def cart_total_cents(lines: list[Line], currency: str) -> int:
    # Quantity check over all lines first.
    for line in lines:
        if line.qty < 1:
            raise ValueError(f"bad quantity for {line.sku}")

    # Then the price check over all lines.
    for line in lines:
        if line.unit_cents < 0:
            raise ValueError(f"bad price for {line.sku}")

    # Then the currency check. Uses the fixed rate table only,
    # so operations' RATE_* overrides never apply here.
    rate = rate_table().get(currency)
    if rate is None:
        raise ValueError(f"unknown currency: {currency}")

    # Sum in EUR cents, then convert once.
    total_eur = sum(line.unit_cents * line.qty for line in lines)
    return convert_cents(total_eur, rate)


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    assert cart_total_cents([Line("A", 1000, 2)], "USD") == 2170
    assert cart_total_cents([], "GBP") == 0
    assert cart_total_cents([Line("A", 1000, 2)], "EUR") == 2000
    assert raises(lambda: cart_total_cents([Line("A", 5, 1)], "JPY"), "unknown currency: JPY")
    assert raises(lambda: cart_total_cents([Line("A", 5, 0)], "EUR"), "bad quantity for A")
    assert raises(lambda: cart_total_cents([Line("B", -1, 1), Line("C", 5, 0)], "EUR"),
                  "bad quantity for C")
    assert raises(lambda: cart_total_cents([Line("B", -1, 1)], "JPY"), "bad price for B")
    print("all tests passed")
