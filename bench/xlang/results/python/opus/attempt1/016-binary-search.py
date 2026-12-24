def binary_search(xs: list[int], target: int) -> int | None:
    """Return the index of target in the sorted list xs, or None if absent."""
    lo, hi = 0, len(xs)
    while lo < hi:
        mid = (lo + hi) // 2
        if xs[mid] < target:
            lo = mid + 1
        else:
            hi = mid
    if lo < len(xs) and xs[lo] == target:
        return lo
    return None


if __name__ == "__main__":
    assert binary_search([1, 3, 5, 7, 9], 7) == 3
    assert binary_search([], 1) is None
    assert binary_search([1, 3, 5], 4) is None
    assert binary_search([1, 3, 5], 0) is None
    assert binary_search([1, 3, 5], 6) is None
    assert binary_search([2], 2) == 0
    data = list(range(-50, 50, 2))
    for i, x in enumerate(data):
        assert binary_search(data, x) == i
        assert binary_search(data, x + 1) is None
    print("All tests passed.")
