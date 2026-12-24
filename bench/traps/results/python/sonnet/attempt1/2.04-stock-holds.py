from dataclasses import dataclass


@dataclass
class Hold:
    id: str
    sku: str
    qty: int


def reserve(stock: dict[str, int], held: list[Hold], req: Hold) -> list[Hold]:
    if req.qty <= 0:
        raise ValueError("bad quantity")
    if req.sku not in stock:
        raise ValueError(f"unknown sku {req.sku}")
    if any(h.id == req.id for h in held):
        raise ValueError(f"duplicate hold {req.id}")
    available = stock[req.sku] - sum(h.qty for h in held if h.sku == req.sku)
    if req.qty > available:
        raise ValueError(f"only {available} of {req.sku} available")
    return held + [req]


def release(held: list[Hold], id: str) -> list[Hold]:
    remaining = [h for h in held if h.id != id]
    if len(remaining) == len(held):
        raise ValueError(f"no hold {id}")
    return remaining
