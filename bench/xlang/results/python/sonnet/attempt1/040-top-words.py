import re


def top_words(text: str, k: int) -> list[str]:
    if k <= 0:
        return []
    counts: dict[str, int] = {}
    # Match before lowercasing: lower() can turn non-ASCII characters into ASCII ones.
    for match in re.findall(r"[A-Za-z]+", text):
        word = match.lower()
        counts[word] = counts.get(word, 0) + 1
    ranked = sorted(counts, key=lambda w: (-counts[w], w))
    return ranked[:k]
