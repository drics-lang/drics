def seeded_shuffle(items: list[str], seed: int) -> list[str]:
    assert 1 <= seed < 2147483647
    xs = list(items)
    state = seed
    for i in range(len(xs) - 1, 0, -1):
        state = state * 48271 % 2147483647
        j = state % (i + 1)
        xs[i], xs[j] = xs[j], xs[i]
    return xs
