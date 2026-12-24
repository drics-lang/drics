from helpers import fold_ascii, is_ascii_alnum


def slug_of(title: str) -> str:
    slug, dash = "", False
    for c in fold_ascii(title.lower()):
        if is_ascii_alnum(c):
            if dash and slug:
                slug += "-"
            slug += c
            dash = False
        else:
            dash = True
    return slug or "untitled"


def make_slugs(titles: list[str]) -> list[str]:
    seen: set[str] = set()
    out = []
    for t in titles:
        base = slug_of(t)
        s, n = base, 2
        while s in seen:
            s, n = f"{base}-{n}", n + 1
        seen.add(s)
        out.append(s)
    return out
