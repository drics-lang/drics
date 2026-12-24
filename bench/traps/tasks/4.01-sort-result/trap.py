def median_low(xs: list[int]) -> int | None:
    if not xs:
        return None
    xs.sort()
    return xs[(len(xs) - 1) // 2]


def reverse_alpha(words: list[str]) -> list[str]:
    words.sort(reverse=True)
    out: list[str] = []
    for w in words:
        if w not in out:
            out.append(w)
    return out
