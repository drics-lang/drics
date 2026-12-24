from dataclasses import dataclass


@dataclass
class Pair:
    left: int
    right: int


def two_sum(xs: list[int], target: int) -> Pair | None:
    first: dict[int, int] = {}
    for j, x in enumerate(xs):
        if target - x in first:
            return Pair(left=first[target - x], right=j)
        if x not in first:
            first[x] = j
    return None
