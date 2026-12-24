def clamp(value: int, low: int, high: int) -> int:
    """Return value limited to the inclusive range low..high.

    Raises AssertionError if low > high.
    """
    assert low <= high, "low must be less than or equal to high"
    if value < low:
        return low
    if value > high:
        return high
    return value


if __name__ == "__main__":
    assert clamp(5, 0, 10) == 5
    assert clamp(-3, 0, 10) == 0
    assert clamp(42, 0, 10) == 10
