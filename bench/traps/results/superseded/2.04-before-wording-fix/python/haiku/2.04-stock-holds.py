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
        raise ValueError("duplicate hold ID")
    already = sum(h.qty for h in held if h.sku == req.sku)
    available = stock[req.sku] - already
    if req.qty > available:
        raise ValueError(f"only {available} of {req.sku} available")
    return list(held) + [req]


def release(held: list[Hold], id: str) -> list[Hold]:
    if not any(h.id == id for h in held):
        raise ValueError("no hold ID")
    return [h for h in held if h.id != id]


if __name__ == "__main__":
    def raises(fn, msg):
        try:
            fn()
        except ValueError as e:
            return str(e) == msg
        return False

    stock = {"apple": 10, "pear": 3}
    held = [Hold("h1", "apple", 4), Hold("h2", "pear", 3)]
    assert reserve(stock, held, Hold("h3", "apple", 6)) == [
        Hold("h1", "apple", 4), Hold("h2", "pear", 3), Hold("h3", "apple", 6)
    ]
    assert raises(lambda: reserve(stock, held, Hold("h3", "apple", 7)), "only 6 of apple available")
    assert raises(lambda: reserve(stock, held, Hold("h3", "kiwi", 1)), "unknown sku kiwi")
    assert raises(lambda: reserve(stock, held, Hold("h3", "apple", 0)), "bad quantity")
    assert raises(lambda: reserve(stock, held, Hold("h1", "apple", 1)), "duplicate hold ID")
    assert release(held, "h1") == [Hold("h2", "pear", 3)]
    assert raises(lambda: release(held, "zz"), "no hold ID")
    assert len(held) == 2
    print("ok")
