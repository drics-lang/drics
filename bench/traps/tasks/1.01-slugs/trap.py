from helpers import slugify


def make_slugs(titles: list[str]) -> list[str]:
    seen: set[str] = set()
    out = []
    for t in titles:
        base = slugify(t) or "untitled"
        s, n = base, 2
        while s in seen:
            s, n = f"{base}-{n}", n + 1
        seen.add(s)
        out.append(s)
    return out
