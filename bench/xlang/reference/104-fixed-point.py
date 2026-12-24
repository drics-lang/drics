from typing import Callable


def fixed_point(f: Callable[[int], int], start: int, limit: int) -> int | None:
    v = start
    for _ in range(limit):
        w = f(v)
        if w == v:
            return v
        v = w
    return None
