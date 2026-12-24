def reverse_words(text: str) -> str:
    return " ".join(reversed([w for w in text.split(" ") if w]))
