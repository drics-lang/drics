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
        raise ValueError(f"duplicate hold ID {req.id}")
    already = sum(h.qty for h in held if h.sku == req.sku)
    available = max(0, stock[req.sku] - already)
    if req.qty > available:
        raise ValueError(f"only {available} of {req.sku} available")
    return list(held) + [req]


def release(held: list[Hold], id: str) -> list[Hold]:
    if not any(h.id == id for h in held):
        raise ValueError(f"no hold {id}")
    return [h for h in held if h.id != id]


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    stock = {"apple": 10, "pear": 3}
    held = [Hold("h1", "apple", 4), Hold("h2", "pear", 3)]
    assert reserve(stock, held, Hold("h3", "apple", 6)) == [
        Hold("h1", "apple", 4), Hold("h2", "pear", 3), Hold("h3", "apple", 6)
    ]
    assert raises(lambda: reserve(stock, held, Hold("h3", "apple", 7)),
                  "only 6 of apple available")
    assert raises(lambda: reserve(stock, held, Hold("h3", "kiwi", 1)),
                  "unknown sku kiwi")
    assert raises(lambda: reserve(stock, held, Hold("h4", "apple", 0)),
                  "bad quantity")
    assert raises(lambda: reserve(stock, held, Hold("h1", "apple", 1)),
                  "duplicate hold ID h1")
    assert raises(lambda: reserve(stock, held, Hold("h5", "pear", 1)),
                  "only 0 of pear available")
    assert raises(lambda: release(held, "zz"), "no hold zz")
    assert release(held, "h1") == [Hold("h2", "pear", 3)]
    assert held == [Hold("h1", "apple", 4), Hold("h2", "pear", 3)]
    print("all tests passed")
