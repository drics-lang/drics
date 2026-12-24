SMALL = {"a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "the", "to"}


def title_case(text: str) -> str:
    parts = text.split(" ")
    idx = [i for i, p in enumerate(parts) if p]
    out = []
    for i, p in enumerate(parts):
        if not p:
            out.append(p)
            continue
        w = p.lower()
        edge = i == idx[0] or i == idx[-1]
        if (edge or w not in SMALL) and "a" <= w[0] <= "z":
            w = w[0].upper() + w[1:]
        out.append(w)
    return " ".join(out)
