def allocate(total: int, weights: list[int]) -> list[int]:
    assert isinstance(total, int) and total >= 0, "total must be a non-negative integer"
    assert isinstance(weights, list), "weights must be a list"
    assert all(isinstance(w, int) and w >= 0 for w in weights), "weights must be non-negative integers"
    weight_sum = sum(weights)
    assert weight_sum > 0, "sum of weights must be positive"

    parts = []
    remainders = []
    for w in weights:
        quotient, remainder = divmod(total * w, weight_sum)
        parts.append(quotient)
        remainders.append(remainder)

    leftover = total - sum(parts)
    # The sort is stable, so equal remainders keep ascending index order.
    order = sorted(range(len(weights)), key=lambda i: remainders[i], reverse=True)
    for i in order[:leftover]:
        parts[i] += 1

    assert len(parts) == len(weights) and sum(parts) == total, "postcondition broken"
    return parts


if __name__ == "__main__":
    assert allocate(100, [1, 1, 1]) == [34, 33, 33]
    assert allocate(7, [2, 2, 2, 2]) == [2, 2, 2, 1]
