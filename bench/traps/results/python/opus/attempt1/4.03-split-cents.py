def split_cents(total: int, weights: list[int]) -> list[int]:
    """Split total cents in proportion to weights (largest remainder method)."""
    if total < 0:
        raise ValueError("negative total")
    if any(w < 0 for w in weights):
        raise ValueError("negative weight")
    weight_sum = sum(weights)
    if weight_sum == 0:
        raise ValueError("no weights")

    shares = []
    remainders = []
    for w in weights:
        quotient, remainder = divmod(total * w, weight_sum)
        shares.append(quotient)
        remainders.append(remainder)

    leftover = total - sum(shares)
    # Largest remainder first; ties go to the earlier index.
    order = sorted(range(len(weights)), key=lambda i: (-remainders[i], i))
    for i in order[:leftover]:
        shares[i] += 1
    return shares


if __name__ == "__main__":
    def error_of(total, weights):
        try:
            split_cents(total, weights)
        except ValueError as e:
            return str(e)
        return None

    assert split_cents(100, [1, 1, 1]) == [34, 33, 33]
    assert split_cents(10, [3, 1]) == [8, 2]
    assert split_cents(0, [1, 2]) == [0, 0]
    assert split_cents(5, [0, 1, 0]) == [0, 5, 0]
    assert sum(split_cents(10**12, list(range(1, 1001)))) == 10**12
    assert error_of(5, []) == "no weights"
    assert error_of(5, [0, 0]) == "no weights"
    assert error_of(-1, [-1]) == "negative total"
    assert error_of(5, [1, -1]) == "negative weight"
    print("ok")
