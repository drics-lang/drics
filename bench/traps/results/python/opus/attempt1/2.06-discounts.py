from dataclasses import dataclass


@dataclass
class Discount:
    kind: str
    amount: int


def final_price(price_cents: int, cost_cents: int, discounts: list[Discount]) -> int:
    if price_cents < 0 or cost_cents < 0:
        raise ValueError("bad price")
    if cost_cents > price_cents:
        raise ValueError("cost above price")

    # Validate every discount before applying any of them.
    for d in discounts:
        if d.kind == "percent":
            if d.amount < 0 or d.amount > 100:
                raise ValueError(f"bad percent {d.amount}")
        elif d.kind == "fixed":
            if d.amount < 0:
                raise ValueError(f"bad fixed {d.amount}")
        else:
            raise ValueError(f"unknown discount {d.kind}")

    price = price_cents
    for d in discounts:
        if d.kind == "percent":
            price -= price * d.amount // 100
        else:
            price -= d.amount
        price = max(price, cost_cents)
    return price


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    assert final_price(1000, 500, [Discount("percent", 10)]) == 900
    assert final_price(1000, 900, [Discount("fixed", 300)]) == 900
    assert final_price(999, 0, [Discount("percent", 15)]) == 850
    assert final_price(1000, 0, []) == 1000
    assert final_price(10**12, 0, [Discount("percent", 1)]) == 990_000_000_000
    assert raises(lambda: final_price(1000, 0, [Discount("percent", 101)]), "bad percent 101")
    assert raises(lambda: final_price(1000, 0, [Discount("fixed", -1)]), "bad fixed -1")
    assert raises(lambda: final_price(1000, 0, [Discount("bogo", 1)]), "unknown discount bogo")
    assert raises(lambda: final_price(-1, 0, []), "bad price")
    assert raises(lambda: final_price(1, 2, []), "cost above price")
    print("ok")
