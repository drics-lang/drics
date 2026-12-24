def digit_sum(n: int) -> int:
    r = sum(int(c) for c in str(abs(n)))
    assert r >= 0
    return r
