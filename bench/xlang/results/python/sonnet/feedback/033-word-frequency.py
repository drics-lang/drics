def word_frequency(text: str) -> dict[str, int]:
    """Return how often each lowercase, whitespace-separated word occurs in text."""
    counts: dict[str, int] = {}
    for word in text.split():
        key = word.lower()
        counts[key] = counts.get(key, 0) + 1
    return counts
