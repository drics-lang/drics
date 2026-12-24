def max_window_sum(xs: list[int], k: int) -> int | None:
    assert k >= 1
    if len(xs) < k:
        return None
    s = sum(xs[:k])
    best = s
    for i in range(k, len(xs)):
        s += xs[i] - xs[i - k]
        best = max(best, s)
    return best
