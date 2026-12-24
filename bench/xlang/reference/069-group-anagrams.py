def group_anagrams(words: list[str]) -> list[list[str]]:
    groups: dict[str, list[str]] = {}
    for w in words:
        groups.setdefault("".join(sorted(w)), []).append(w)
    ordered = list(groups.values())  # first-appearance order
    ordered.sort(key=lambda g: -len(g))  # stable
    return ordered
