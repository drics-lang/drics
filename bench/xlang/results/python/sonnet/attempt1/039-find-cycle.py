from dataclasses import dataclass
from typing import Callable


@dataclass
class Cycle:
    tail: int
    length: int


def find_cycle(start: int, f: Callable[[int], int]) -> Cycle:
    seen: dict[int, int] = {}
    value = start
    index = 0
    while value not in seen:
        seen[value] = index
        value = f(value)
        index += 1
    tail = seen[value]
    return Cycle(tail=tail, length=index - tail)
