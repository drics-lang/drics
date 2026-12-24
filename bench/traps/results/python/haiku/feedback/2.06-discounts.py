from dataclasses import dataclass


@dataclass
class Discount:
    kind: str
    amount: int


def _validate(price_cents: int, cost_cents: int, discounts: list[Discount]) -> None:
    if price_cents < 0 or cost_cents < 0:
        raise ValueError("bad price")
    if cost_cents > price_cents:
        raise ValueError("cost above price")
    for d in discounts:
        if d.kind == "percent":
            if d.amount < 0 or d.amount > 100:
                raise ValueError(f"bad percent {d.amount}")
        elif d.kind == "fixed":
            if d.amount < 0:
                raise ValueError(f"bad fixed {d.amount}")
        else:
            raise ValueError(f"unknown discount {d.kind}")


def final_price(price_cents: int, cost_cents: int, discounts: list[Discount]) -> int:
    _validate(price_cents, cost_cents, discounts)
    price = price_cents
    for d in discounts:
        if d.kind == "percent":
            price -= (price * d.amount) // 100
        else:  # "fixed"; kind was validated above
            price -= d.amount
        if price < cost_cents:
            price = cost_cents
    return price


if __name__ == "__main__":
    def raises(fn, msg):
        try:
            fn()
        except ValueError as e:
            return str(e) == msg
        return False

    assert final_price(1000, 500, [Discount("percent", 10)]) == 900
    assert final_price(1000, 900, [Discount("fixed", 300)]) == 900
    assert final_price(999, 0, [Discount("percent", 15)]) == 850
    assert final_price(1000, 0, []) == 1000
    assert raises(lambda: final_price(-1, 0, []), "bad price")
    assert raises(lambda: final_price(1000, -1, []), "bad price")
    assert raises(lambda: final_price(1000, 1001, []), "cost above price")
    assert raises(lambda: final_price(1000, 0, [Discount("percent", 101)]), "bad percent 101")
    assert raises(lambda: final_price(1000, 0, [Discount("fixed", -5)]), "bad fixed -5")
    assert raises(lambda: final_price(1000, 0, [Discount("bogus", 1)]), "unknown discount bogus")
    print("all tests passed")
