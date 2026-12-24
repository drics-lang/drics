def most_common_word(text: str) -> str | None:
    """Return the most frequent word in lower case, or None if there are no words.

    Words are separated by one or more space characters. Ties are resolved in
    favour of the word whose first occurrence comes earliest.
    """
    counts: dict[str, int] = {}
    for word in text.split(" "):
        if word:
            key = word.lower()
            counts[key] = counts.get(key, 0) + 1

    if not counts:
        return None

    # Dicts keep insertion order and max() returns the first maximal item,
    # so ties go to the word seen first.
    return max(counts, key=lambda word: counts[word])


if __name__ == "__main__":
    assert most_common_word("the cat and the hat") == "the"
    assert most_common_word("") is None
    assert most_common_word("   ") is None
    assert most_common_word("a b b a") == "a"
    assert most_common_word("b a a b") == "b"
    assert most_common_word("Dog  cat DOG   Cat dog") == "dog"
    assert most_common_word("  Hello ") == "hello"
    print("All tests passed.")
