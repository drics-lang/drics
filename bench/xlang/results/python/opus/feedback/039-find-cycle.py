from dataclasses import dataclass
from typing import Callable, Dict


@dataclass
class Cycle:
    tail: int
    length: int


def find_cycle(start: int, f: Callable[[int], int]) -> Cycle:
    """Return the tail length and cycle length of start, f(start), f(f(start)), ..."""
    first_seen: Dict[int, int] = {}
    value = start
    index = 0
    while value not in first_seen:
        first_seen[value] = index
        value = f(value)
        index += 1
    tail = first_seen[value]
    return Cycle(tail=tail, length=index - tail)


if __name__ == "__main__":
    assert find_cycle(0, lambda x: (x * x + 1) % 10) == Cycle(tail=0, length=6)
    assert find_cycle(5, lambda x: x) == Cycle(tail=0, length=1)
    assert find_cycle(1, lambda x: 2 if x >= 4 else x + 1) == Cycle(tail=1, length=3)
    assert find_cycle(0, lambda x: min(x + 1, 19999)) == Cycle(tail=19999, length=1)
    assert find_cycle(0, lambda x: (x + 1) % 20000) == Cycle(tail=0, length=20000)
    assert find_cycle(-3, lambda x: -x) == Cycle(tail=0, length=2)
    print("All tests passed.")
