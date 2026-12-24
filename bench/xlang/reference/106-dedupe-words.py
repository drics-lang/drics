def dedupe_words(words: list[str]) -> list[str]:
    seen: set[str] = set()
    out = []
    for w in words:
        k = w.lower()
        if k not in seen:
            seen.add(k)
            out.append(w)
    return out
