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

    for d in discounts:
        if d.kind == "percent":
            if not 0 <= d.amount <= 100:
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
