def _is_even(n: int) -> bool:
    return n % 2 == 0


def sum_evens(xs: list[int]) -> int:
    return sum(x for x in xs if _is_even(x))


if __name__ == "__main__":
    assert sum_evens([1, 2, 3, 4]) == 6
    assert sum_evens([]) == 0
    assert sum_evens([1, 3, 5]) == 0
    assert sum_evens([-2, -1, 0, 7]) == -2
    assert sum_evens([0]) == 0
    assert sum_evens([-4, 4]) == 0
    assert sum_evens([10**18, 2]) == 10**18 + 2
    print("All tests passed.")
