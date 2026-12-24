M = 999983


def fib_mod(n: int) -> int:
    # fast doubling: (F(k), F(k+1)) from the bits of n, most significant first
    a, b = 0, 1
    for bit in bin(n)[2:]:
        c = a * ((2 * b - a) % M) % M
        d = (a * a + b * b) % M
        if bit == "1":
            a, b = d, (c + d) % M
        else:
            a, b = c, d
    return a
