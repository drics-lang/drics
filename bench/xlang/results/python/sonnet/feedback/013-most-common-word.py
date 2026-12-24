def most_common_word(text: str) -> str | None:
    """Return the most frequent space-separated word in lower case, or None.

    Ties go to the word whose first occurrence comes earliest.
    """
    counts: dict[str, int] = {}
    for word in text.split(" "):
        if word:
            key = word.lower()
            counts[key] = counts.get(key, 0) + 1

    # Dicts keep insertion order, and max returns the first maximal item.
    return max(counts, key=counts.__getitem__, default=None)
