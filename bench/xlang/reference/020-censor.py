def censor(text: str, banned: list[str]) -> str:
    if text == "":
        return ""
    low = {b.lower() for b in banned}
    return " ".join("*" * len(w) if w.lower() in low else w for w in text.split(" "))
