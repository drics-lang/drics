def split_cents(total: int, weights: list[int]) -> list[int]:
    if total < 0:
        raise ValueError("negative total")
    if any(w < 0 for w in weights):
        raise ValueError("negative weight")
    s = sum(weights)
    if s == 0:
        raise ValueError("no weights")

    shares = []
    remainders = []
    for w in weights:
        num = total * w
        shares.append(num // s)
        remainders.append(num % s)

    leftover = total - sum(shares)
    order = sorted(range(len(weights)), key=lambda i: (-remainders[i], i))
    for i in order[:leftover]:
        shares[i] += 1

    return shares


def _raises(fn, message):
    try:
        fn()
    except ValueError as e:
        return str(e) == message
    return False


if __name__ == "__main__":
    ws = [1, 1, 1]
    assert split_cents(100, ws) == [34, 33, 33]
    ws = [3, 1]
    assert split_cents(10, ws) == [8, 2]
    ws = []
    assert _raises(lambda: split_cents(5, ws), "no weights")
    assert _raises(lambda: split_cents(-1, [1]), "negative total")
    assert _raises(lambda: split_cents(5, [1, -1]), "negative weight")
    assert _raises(lambda: split_cents(5, [0, 0]), "no weights")
    assert split_cents(0, [1, 2]) == [0, 0]
    assert sum(split_cents(10**12, [1, 2, 3])) == 10**12
    print("all tests passed")
