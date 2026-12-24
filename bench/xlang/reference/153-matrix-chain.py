from dataclasses import dataclass


@dataclass
class Chain:
    cost: int
    order: str


def _check(dims):
    assert 2 <= len(dims) <= 27 and all(d >= 1 for d in dims)


def chain_order(dims: list[int]) -> Chain:
    _check(dims)
    n = len(dims) - 1
    best = [[0] * n for _ in range(n)]
    split = [[0] * n for _ in range(n)]
    for length in range(2, n + 1):
        for i in range(n - length + 1):
            j = i + length - 1
            b = None
            for k in range(i, j):
                c = best[i][k] + best[k + 1][j] + dims[i] * dims[k + 1] * dims[j + 1]
                if b is None or c < b:
                    b, split[i][j] = c, k
            best[i][j] = b

    def show(i, j):
        if i == j:
            return chr(65 + i)
        k = split[i][j]
        return "(" + show(i, k) + show(k + 1, j) + ")"

    return Chain(best[0][n - 1], show(0, n - 1))


def chain_cost(dims: list[int], order: str) -> int:
    _check(dims)
    n = len(dims) - 1
    pos = 0
    nxt = 0  # the next matrix expected

    def parse():
        # returns (first, last, cost) of the run parsed
        nonlocal pos, nxt
        if pos >= len(order):
            raise ValueError("bad order")
        ch = order[pos]
        if ch == "(":
            pos += 1
            a = parse()
            b = parse()
            if pos >= len(order) or order[pos] != ")":
                raise ValueError("bad order")
            pos += 1
            return a[0], b[1], a[2] + b[2] + dims[a[0]] * dims[a[1] + 1] * dims[b[1] + 1]
        if ch == chr(65 + nxt) and nxt < n:
            pos += 1
            nxt += 1
            return nxt - 1, nxt - 1, 0
        raise ValueError("bad order")

    r = parse()
    if pos != len(order) or nxt != n:
        raise ValueError("bad order")
    return r[2]
