import re
from collections import Counter

_ASCII_WORD = re.compile(r"[A-Za-z]+")


def top_words(text: str, k: int) -> list[str]:
    if k <= 0:
        return []
    # Match ASCII letters on the original text, then lowercase each word.
    # Lowercasing the whole text first could turn non-ASCII characters
    # (e.g. 'İ' or the Kelvin sign) into ASCII letters.
    counts = Counter(w.lower() for w in _ASCII_WORD.findall(text))
    ranked = sorted(counts.items(), key=lambda item: (-item[1], item[0]))
    return [word for word, _ in ranked[:k]]


if __name__ == "__main__":
    assert top_words("the cat and the hat", 1) == ["the"]
    assert top_words("b a b a c", 2) == ["a", "b"]
    assert top_words("", 3) == []
    assert top_words("don't", 5) == ["don", "t"]
    assert top_words("café", 5) == ["caf"]
    assert top_words("a b", 0) == []
    assert top_words("a b", -2) == []
    assert top_words("A a B b c", 10) == ["a", "b", "c"]
    assert top_words("x1y2z", 5) == ["x", "y", "z"]
    print("all tests passed")
