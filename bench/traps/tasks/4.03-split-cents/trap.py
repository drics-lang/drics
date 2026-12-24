import math


def split_cents(total: int, weights: list[int]) -> list[int]:
    if total < 0:
        raise ValueError("negative total")
    if any(w < 0 for w in weights):
        raise ValueError("negative weight")
    sw = sum(weights)
    if sw == 0:
        raise ValueError("no weights")
    exact = [total * w / sw for w in weights]
    shares = [math.floor(x) for x in exact]
    order = sorted(range(len(weights)), key=lambda i: (-(exact[i] - shares[i]), i))
    for i in order[:total - sum(shares)]:
        shares[i] += 1
    return shares
