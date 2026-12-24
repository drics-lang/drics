def clamp(value: int, low: int, high: int) -> int:
    assert low <= high, "low must be <= high"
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
    assert clamp(7, 7, 7) == 7
    try:
        clamp(1, 5, 0)
    except AssertionError:
        pass
    else:
        raise SystemExit("expected AssertionError for low > high")
    print("all tests passed")
