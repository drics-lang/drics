def _lcp(a: str, b: str) -> int:
    n = 0
    while n < len(a) and n < len(b) and a[n] == b[n]:
        n += 1
    return n


def unique_prefixes(words: list[str]) -> list[str]:
    ds = sorted(set(words))
    best = {}
    for i, w in enumerate(ds):
        m = 0
        if i > 0:
            m = max(m, _lcp(w, ds[i - 1]))
        if i + 1 < len(ds):
            m = max(m, _lcp(w, ds[i + 1]))
        best[w] = w[:min(len(w), m + 1)]
    return [best[w] for w in words]
