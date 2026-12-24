def median_low(xs: list[int]) -> int | None:
    if not xs:
        return None
    return sorted(xs)[(len(xs) - 1) // 2]


def reverse_alpha(words: list[str]) -> list[str]:
    return sorted(set(words), reverse=True)
