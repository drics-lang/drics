from dataclasses import dataclass
from typing import Callable


@dataclass
class Cycle:
    tail: int
    length: int


def find_cycle(start: int, f: Callable[[int], int]) -> Cycle:
    seen = {}
    x, i = start, 0
    while x not in seen:
        seen[x] = i
        x = f(x)
        i += 1
    return Cycle(seen[x], i - seen[x])
