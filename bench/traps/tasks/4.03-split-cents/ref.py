def split_cents(total: int, weights: list[int]) -> list[int]:
    if total < 0:
        raise ValueError("negative total")
    if any(w < 0 for w in weights):
        raise ValueError("negative weight")
    sw = sum(weights)
    if sw == 0:
        raise ValueError("no weights")
    shares = [total * w // sw for w in weights]
    order = sorted(range(len(weights)), key=lambda i: (-(total * weights[i] % sw), i))
    for i in order[:total - sum(shares)]:
        shares[i] += 1
    return shares
