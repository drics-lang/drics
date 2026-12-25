def gray_code(n: int) -> list[int]:
    assert 0 <= n <= 16
    return [i ^ (i >> 1) for i in range(1 << n)]
