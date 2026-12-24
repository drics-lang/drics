import math


def average(xs: list[int]) -> float | None:
    if not xs:
        return None
    return math.fsum(xs) / len(xs)


if __name__ == "__main__":
    assert average([1, 2, 3, 4]) == 2.5
    assert average([]) is None
    assert average([5]) == 5.0
    assert average([-1, 1]) == 0.0
    assert average([0, 0, 0]) == 0.0
    assert isinstance(average([1, 2]), float)
    assert average([10**18, 10**18]) == 1e18
    print("all tests passed")
