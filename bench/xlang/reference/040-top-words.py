import re


def top_words(text: str, k: int) -> list[str]:
    if k <= 0:
        return []
    counts = {}
    for w in re.findall(r"[A-Za-z]+", text):
        w = w.lower()
        counts[w] = counts.get(w, 0) + 1
    return sorted(counts, key=lambda w: (-counts[w], w))[:k]
