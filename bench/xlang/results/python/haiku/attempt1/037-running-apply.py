from typing import Callable


def running_apply(xs: list[int], f: Callable[[int, int], int]) -> list[int]:
    if not xs:
        return []
    result = [xs[0]]
    for item in xs[1:]:
        result.append(f(result[-1], item))
    return result


if __name__ == "__main__":
    assert running_apply([1, 2, 3, 4], lambda a, b: a + b) == [1, 3, 6, 10]
    assert running_apply([], lambda a, b: a + b) == []
    assert running_apply([3, 1, 4, 1, 5], lambda a, b: max(a, b)) == [3, 3, 4, 4, 5]
    assert running_apply([10, 3, 2], lambda a, b: a - b) == [10, 7, 5]
    assert running_apply([7], lambda a, b: a + b) == [7]
    print("all tests passed")
