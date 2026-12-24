def most_common_word(text: str) -> str | None:
    counts = {}
    for w in text.split(" "):
        if w:
            counts[w.lower()] = counts.get(w.lower(), 0) + 1
    best = None
    for w, c in counts.items():
        if best is None or c > counts[best]:
            best = w
    return best
