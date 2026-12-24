def count_words(text: str) -> int:
    return sum(1 for word in text.split(" ") if word)
