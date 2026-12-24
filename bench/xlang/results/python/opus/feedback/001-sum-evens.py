def sum_evens(xs: list[int]) -> int:
    """Return the sum of the even numbers in xs (0 if there are none)."""
    return sum(x for x in xs if x % 2 == 0)


if __name__ == "__main__":
    assert sum_evens([1, 2, 3, 4]) == 6
    assert sum_evens([]) == 0
    assert sum_evens([1, 3, 5]) == 0
    assert sum_evens([-2, -3, 0, 4]) == 2
    assert sum_evens([-4, -2]) == -6
    print("All tests passed.")
