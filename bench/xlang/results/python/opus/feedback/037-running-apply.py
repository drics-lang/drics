from itertools import accumulate
from typing import Callable


def running_apply(xs: list[int], f: Callable[[int, int], int]) -> list[int]:
    """Return the running results of combining the items of xs with f.

    f is called exactly once for each item after the first, left to right,
    as f(previous_result, next_item).
    """
    return list(accumulate(xs, f))


if __name__ == "__main__":
    assert running_apply([1, 2, 3, 4], lambda a, b: a + b) == [1, 3, 6, 10]
    assert running_apply([], lambda a, b: a + b) == []
    assert running_apply([3, 1, 4, 1, 5], lambda a, b: max(a, b)) == [3, 3, 4, 4, 5]
    assert running_apply([10, 3, 2], lambda a, b: a - b) == [10, 7, 5]

    calls = []

    def record(a: int, b: int) -> int:
        calls.append((a, b))
        return a + b

    assert running_apply([7], record) == [7]
    assert calls == []
    assert running_apply([1, 2, 3], record) == [1, 3, 6]
    assert calls == [(1, 2), (3, 3)]
    print("All tests passed.")
