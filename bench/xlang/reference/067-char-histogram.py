def char_histogram(text: str) -> dict[str, int]:
    counts: dict[str, int] = {}
    for c in text:
        if c == " " or c == "\n":
            continue
        if "A" <= c <= "Z":
            c = c.lower()
        counts[c] = counts.get(c, 0) + 1
    return counts
