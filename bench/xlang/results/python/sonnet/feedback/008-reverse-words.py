def reverse_words(text: str) -> str:
    """Return the space-separated words of text in reverse order."""
    words = [word for word in text.split(" ") if word]
    return " ".join(reversed(words))
