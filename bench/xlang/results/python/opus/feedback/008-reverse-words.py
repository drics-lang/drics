def reverse_words(text: str) -> str:
    """Return the space-separated words of text in reverse order.

    Only the space character separates words; other whitespace
    (tabs, newlines) is treated as part of a word.
    """
    words = [word for word in text.split(" ") if word]
    return " ".join(reversed(words))


if __name__ == "__main__":
    assert reverse_words("hello big world") == "world big hello"
    assert reverse_words("") == ""
    assert reverse_words("     ") == ""
    assert reverse_words("  one  ") == "one"
    assert reverse_words("a   b") == "b a"
    assert reverse_words("a\tb c") == "c a\tb"
