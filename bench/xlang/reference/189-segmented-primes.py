def primes_between(lo: int, hi: int) -> list[int]:
    assert 0 <= lo <= hi <= 10**10 and hi - lo <= 200000
    r = 1
    while (r + 1) * (r + 1) <= hi:
        r += 1
    base = bytearray([1]) * (r + 1)
    base[0:2] = b"\x00\x00"[: min(2, r + 1)]
    for i in range(2, r + 1):
        if i * i > r:
            break
        if base[i]:
            base[i * i::i] = bytearray(len(base[i * i::i]))
    seg = bytearray([1]) * (hi - lo + 1)
    for p in range(2, r + 1):
        if not base[p]:
            continue
        start = max(p * p, (lo + p - 1) // p * p)
        for m in range(start, hi + 1, p):
            seg[m - lo] = 0
    return [lo + i for i, f in enumerate(seg) if f and lo + i >= 2]
