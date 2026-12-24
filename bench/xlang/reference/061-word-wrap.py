def word_wrap(text: str, width: int) -> list[str]:
    assert width >= 1
    pieces = []
    for w in text.split():
        while len(w) > width:
            pieces.append(w[:width])
            w = w[width:]
        pieces.append(w)
    lines = []
    cur = ""
    for p in pieces:
        if cur == "":
            cur = p
        elif len(cur) + 1 + len(p) <= width:
            cur += " " + p
        else:
            lines.append(cur)
            cur = p
    if cur:
        lines.append(cur)
    return lines
