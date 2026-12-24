def word_frequency(text: str) -> dict[str, int]:
    out = {}
    for w in text.split():
        w = w.lower()
        out[w] = out.get(w, 0) + 1
    return out
