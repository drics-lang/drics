def average(xs: list[int]) -> float | None:
    """Return the arithmetic mean of xs as a float, or None if xs is empty."""
    if not xs:
        return None
    return sum(xs) / len(xs)


if __name__ == "__main__":
    assert average([1, 2, 3, 4]) == 2.5
    assert average([]) is None
    assert average([5]) == 5.0
