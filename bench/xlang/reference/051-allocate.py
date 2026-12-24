def allocate(total: int, weights: list[int]) -> list[int]:
    assert total >= 0 and all(w >= 0 for w in weights) and sum(weights) > 0
    W = sum(weights)
    parts = [total * w // W for w in weights]
    rems = [total * w % W for w in weights]
    left = total - sum(parts)
    for i in sorted(range(len(weights)), key=lambda i: (-rems[i], i))[:left]:
        parts[i] += 1
    assert len(parts) == len(weights) and sum(parts) == total
    return parts
