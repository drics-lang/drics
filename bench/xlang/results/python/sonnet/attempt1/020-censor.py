def censor(text: str, banned: list[str]) -> str:
    banned_folded = {word.casefold() for word in banned}
    return " ".join(
        "*" * len(word) if word.casefold() in banned_folded else word
        for word in text.split(" ")
    )
