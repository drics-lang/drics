def distinct_permutations(letters: str) -> list[str]:
    counts: dict[str, int] = {}
    for c in letters:
        counts[c] = counts.get(c, 0) + 1
    keys = sorted(counts)
    out: list[str] = []

    def go(prefix: str, left: int) -> None:
        if left == 0:
            out.append(prefix)
            return
        for c in keys:
            if counts[c] > 0:
                counts[c] -= 1
                go(prefix + c, left - 1)
                counts[c] += 1

    go("", len(letters))
    return out
