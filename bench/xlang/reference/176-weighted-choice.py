import random


def weighted_choice(items: list[str], weights: list[int]) -> str:
    if len(items) != len(weights):
        raise ValueError("length mismatch")
    if not items:
        raise ValueError("no items")
    for i, w in enumerate(weights):
        if w < 0:
            raise ValueError(f"negative weight at {i}")
    total = sum(weights)
    if total == 0:
        raise ValueError("zero total")
    r = random.randrange(total)
    for it, w in zip(items, weights):
        if r < w:
            return it
        r -= w
    raise AssertionError("unreachable")
