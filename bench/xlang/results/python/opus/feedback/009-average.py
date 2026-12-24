def average(xs: list[int]) -> float | None:
    """Return the arithmetic mean of xs as a float, or None if xs is empty."""
    if not xs:
        return None
    # Integer sum is exact; int / int true division is correctly rounded,
    # even when the sum itself is too large to convert to a float.
    return float(sum(xs) / len(xs))


if __name__ == "__main__":
    assert average([1, 2, 3, 4]) == 2.5
    assert average([]) is None
    assert average([5]) == 5.0
    assert isinstance(average([5]), float)
    assert average([-1, 1]) == 0.0
    assert average([-3, -4]) == -3.5
    assert average([10**308] * 10) == 1e308
    print("All tests passed.")
