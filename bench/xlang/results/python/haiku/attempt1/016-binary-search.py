def _bisect(xs: list[int], target: int) -> int | None:
    lo, hi = 0, len(xs) - 1
    while lo <= hi:
        mid = (lo + hi) // 2
        value = xs[mid]
        if value == target:
            return mid
        if value < target:
            lo = mid + 1
        else:
            hi = mid - 1
    return None


def binary_search(xs: list[int], target: int) -> int | None:
    return _bisect(xs, target)


if __name__ == "__main__":
    assert binary_search([1, 3, 5, 7, 9], 7) == 3
    assert binary_search([], 1) is None
    assert binary_search([1, 3, 5], 4) is None
    assert binary_search([1, 3, 5], 1) == 0
    assert binary_search([1, 3, 5], 5) == 2
    assert binary_search([42], 42) == 0
    assert binary_search([42], 7) is None
    assert binary_search([-10, -3, 0, 8], -10) == 0
    assert binary_search([-10, -3, 0, 8], 8) == 3
    assert binary_search([-10, -3, 0, 8], 9) is None
    print("All tests passed.")
