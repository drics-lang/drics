from typing import Callable


def apply_n(f: Callable[[int], int], x: int, n: int) -> int:
    assert n >= 0
    for _ in range(n):
        x = f(x)
    return x
