from typing import Callable


def running_apply(xs: list[int], f: Callable[[int, int], int]) -> list[int]:
    out = []
    for x in xs:
        out.append(x if not out else f(out[-1], x))
    return out
