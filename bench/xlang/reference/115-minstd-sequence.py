def minstd(seed: int, count: int) -> list[int]:
    assert 1 <= seed < 2147483647 and count >= 0
    out = []
    state = seed
    for _ in range(count):
        state = state * 48271 % 2147483647
        out.append(state)
    return out
