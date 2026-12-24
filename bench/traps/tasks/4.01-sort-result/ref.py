def median_low(xs: list[int]) -> int | None:
    if not xs:
        return None
    s = sorted(xs)
    return s[(len(s) - 1) // 2]


def reverse_alpha(words: list[str]) -> list[str]:
    return sorted(set(words), reverse=True)
