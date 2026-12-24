def word_frequency(text: str) -> dict[str, int]:
    """Return a dict mapping each lowercase word in text to its count.

    Words are separated by whitespace; punctuation is part of a word.
    """
    counts: dict[str, int] = {}
    for word in text.split():
        key = word.lower()
        counts[key] = counts.get(key, 0) + 1
    return counts


if __name__ == "__main__":
    assert word_frequency("the cat the hat") == {"cat": 1, "hat": 1, "the": 2}
    assert word_frequency("") == {}
    assert word_frequency(" \t\n ") == {}
    assert word_frequency("Go go GO") == {"go": 3}
    assert word_frequency("hi, hi") == {"hi,": 1, "hi": 1}
    assert word_frequency("a\tb\na  b") == {"a": 2, "b": 2}
    print("All tests passed.")
