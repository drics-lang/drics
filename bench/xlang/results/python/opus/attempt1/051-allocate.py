def allocate(total: int, weights: list[int]) -> list[int]:
    """Split total proportionally to weights using the largest remainder method."""
    assert isinstance(total, int) and not isinstance(total, bool), "total must be an int"
    assert total >= 0, "total must be >= 0"
    assert all(
        isinstance(w, int) and not isinstance(w, bool) for w in weights
    ), "weights must be ints"
    assert all(w >= 0 for w in weights), "weights must be >= 0"
    weight_sum = sum(weights)
    assert weight_sum > 0, "the sum of the weights must be > 0"

    parts = []
    remainders = []
    for w in weights:
        quotient, remainder = divmod(total * w, weight_sum)
        parts.append(quotient)
        remainders.append(remainder)

    leftover = total - sum(parts)
    assert 0 <= leftover < len(parts), "leftover must be less than the number of parts"

    # Largest remainder first; ties go to the smaller index.
    order = sorted(range(len(parts)), key=lambda i: (-remainders[i], i))
    for i in order[:leftover]:
        parts[i] += 1

    assert len(parts) == len(weights), "one part per weight"
    assert sum(parts) == total, "parts must add up to total"
    assert all(
        0 <= p * weight_sum - total * w + r <= weight_sum
        for p, w, r in zip(parts, weights, remainders)
    ), "each part must be its floor share or one more"
    return parts


if __name__ == "__main__":
    assert allocate(100, [1, 1, 1]) == [34, 33, 33]
    assert allocate(7, [2, 2, 2, 2]) == [2, 2, 2, 1]
    assert allocate(0, [1, 2]) == [0, 0]
    assert allocate(10, [0, 1, 0]) == [0, 10, 0]
    assert sum(allocate(10**15, [i % 300 for i in range(3000)])) == 10**15
    for bad_total, bad_weights in [(5, [0, 0]), (5, []), (-1, [1]), (5, [2, -1])]:
        try:
            allocate(bad_total, bad_weights)
        except AssertionError:
            pass
        else:
            raise SystemExit("invalid input was accepted")
    print("all tests passed")
