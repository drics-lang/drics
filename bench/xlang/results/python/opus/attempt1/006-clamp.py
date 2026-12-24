def clamp(value: int, low: int, high: int) -> int:
    """Return value limited to the inclusive range low..high.

    Precondition: low <= high (AssertionError otherwise).
    """
    assert low <= high, f"clamp requires low <= high, got low={low}, high={high}"
    if value < low:
        return low
    if value > high:
        return high
    return value


if __name__ == "__main__":
    assert clamp(5, 0, 10) == 5
    assert clamp(-3, 0, 10) == 0
    assert clamp(42, 0, 10) == 10
    assert clamp(0, 0, 10) == 0
    assert clamp(10, 0, 10) == 10
    assert clamp(7, 3, 3) == 3
    assert clamp(-7, -10, -5) == -7

    try:
        clamp(1, 10, 0)
    except AssertionError:
        pass
    else:
        raise SystemExit("expected AssertionError when low > high")

    print("all tests passed")
