def allocate(total: int, weights: list[int]) -> list[int]:
    # Preconditions
    assert isinstance(total, int) and not isinstance(total, bool), "total must be an int"
    assert isinstance(weights, list), "weights must be a list"
    assert all(isinstance(w, int) and not isinstance(w, bool) for w in weights), \
        "every weight must be an int"
    assert total >= 0, "total must be >= 0"
    assert all(w >= 0 for w in weights), "every weight must be >= 0"

    W = sum(weights)
    assert W > 0, "sum of weights must be > 0"

    n = len(weights)

    # Floor shares and exact remainders (integer arithmetic, no floats)
    base = [(total * w) // W for w in weights]
    rem = [(total * w) % W for w in weights]

    leftover = total - sum(base)
    # Each fractional part is < 1, so the leftover is strictly less than n.
    assert 0 <= leftover <= n, "leftover must be between 0 and number of parts"

    # Largest remainder first; ties broken by smaller index.
    order = sorted(range(n), key=lambda i: (-rem[i], i))

    result = base[:]
    for i in order[:leftover]:
        result[i] += 1

    # Postconditions
    assert len(result) == n, "one part per weight"
    assert sum(result) == total, "parts must add up to total"
    assert all(x >= 0 for x in result), "parts must be non-negative"

    return result


if __name__ == "__main__":
    assert allocate(100, [1, 1, 1]) == [34, 33, 33]
    assert allocate(7, [2, 2, 2, 2]) == [2, 2, 2, 1]
    assert allocate(0, [3, 1]) == [0, 0]
    assert allocate(10, [0, 5, 0, 5]) == [0, 5, 0, 5]

    try:
        allocate(5, [0, 0])
    except AssertionError:
        pass
    else:
        raise SystemExit("expected AssertionError for zero weights")

    try:
        allocate(-1, [1])
    except AssertionError:
        pass
    else:
        raise SystemExit("expected AssertionError for negative total")

    try:
        allocate(5, [])
    except AssertionError:
        pass
    else:
        raise SystemExit("expected AssertionError for empty weights")

    big = allocate(10**15, [1] * 3000)
    assert sum(big) == 10**15 and len(big) == 3000
