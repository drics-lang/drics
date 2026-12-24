def largest(xs: list[int]) -> int | None:
    """Return the largest number in xs, or None if xs is empty."""
    return max(xs, default=None)


if __name__ == "__main__":
    assert largest([3, 9, 2]) == 9
    assert largest([]) is None
    assert largest([-5, -2, -9]) == -2
    assert largest([0]) == 0
    assert largest([4, 4, 4]) == 4
    print("All tests passed.")
