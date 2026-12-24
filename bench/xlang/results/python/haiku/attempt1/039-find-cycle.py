from dataclasses import dataclass
from typing import Callable


@dataclass
class Cycle:
    tail: int
    length: int


def find_cycle(start: int, f: Callable[[int], int]) -> Cycle:
    seen: dict[int, int] = {}
    x = start
    i = 0
    while x not in seen:
        seen[x] = i
        x = f(x)
        i += 1
    tail = seen[x]
    length = i - tail
    return Cycle(tail=tail, length=length)


if __name__ == "__main__":
    assert find_cycle(0, lambda x: (x * x + 1) % 10) == Cycle(tail=0, length=6)
    assert find_cycle(5, lambda x: x) == Cycle(tail=0, length=1)
    assert find_cycle(1, lambda x: 2 if x >= 4 else x + 1) == Cycle(tail=1, length=3)
    assert find_cycle(0, lambda x: 0) == Cycle(tail=0, length=1)
    assert find_cycle(7, lambda x: 3 if x == 7 else 3) == Cycle(tail=1, length=1)
    print("all tests passed")
