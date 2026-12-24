from typing import Callable


def partition_by(xs: list[int], pred: Callable[[int], bool]) -> list[list[int]]:
    yes, no = [], []
    for x in xs:
        (yes if pred(x) else no).append(x)
    return [yes, no]
