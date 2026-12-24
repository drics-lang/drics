def count_words(text: str) -> int:
    """Return the number of maximal runs of non-space characters in text."""
    # Split on the space character only, so other Unicode whitespace
    # (e.g. non-breaking spaces) counts as part of a word.
    return sum(1 for part in text.split(" ") if part)


if __name__ == "__main__":
    assert count_words("hello world") == 2
    assert count_words("") == 0
    assert count_words("   ") == 0
    assert count_words("  a  b ") == 2
    assert count_words("one") == 1
    assert count_words("a\u00a0b") == 1
    print("All tests passed.")
