import random


def pick_sample(items: list[int], k: int) -> list[int]:
    if k < 0:
        raise ValueError("bad k")
    if k > len(items):
        raise ValueError("not enough items")
    positions = random.sample(range(len(items)), k)
    return sorted(items[p] for p in positions)
