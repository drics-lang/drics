def split_cents(total: int, weights: list[int]) -> list[int]:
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
        share, remainder = divmod(total * w, weight_sum)
        shares.append(share)
        remainders.append(remainder)

    leftover = total - sum(shares)
    # sorted() is stable, so equal remainders keep the earlier index first.
    order = sorted(range(len(weights)), key=lambda i: -remainders[i])
    for i in order[:leftover]:
        shares[i] += 1
    return shares
