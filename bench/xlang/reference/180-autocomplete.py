from collections import Counter


def autocomplete(words: list[str], prefix: str, k: int) -> list[str]:
    c = Counter(w for w in words if w.startswith(prefix))
    return sorted(c, key=lambda w: (-c[w], w))[:k]
