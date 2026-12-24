import re
from collections import Counter

_WORD_RE = re.compile(r"[A-Za-z]+")


def top_words(text: str, k: int) -> list[str]:
    """Return the k most frequent ASCII-letter words of text, in lowercase.

    Ordered by descending count, then alphabetically.
    """
    if k <= 0:
        return []
    # Match before lowercasing: some non-ASCII characters (e.g. the Kelvin
    # sign) lowercase to ASCII letters and must remain separators.
    counts = Counter(word.lower() for word in _WORD_RE.findall(text))
    ordered = sorted(counts, key=lambda word: (-counts[word], word))
    return ordered[:k]


if __name__ == "__main__":
    assert top_words("the cat and the hat", 1) == ["the"]
    assert top_words("b a b a c", 2) == ["a", "b"]
    assert top_words("", 3) == []
    assert top_words("a b", 0) == []
    assert top_words("a b", -1) == []
    assert top_words("a b", 10) == ["a", "b"]
    assert top_words("don't caf\u00e9", 5) == ["caf", "don", "t"]
    assert top_words("The THE the cat", 1) == ["the"]
    assert top_words("a1b_c", 5) == ["a", "b", "c"]
    assert top_words("\u212a \u0130", 5) == []
    print("All tests passed.")
