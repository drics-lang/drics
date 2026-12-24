from helpers import fold_ascii, is_ascii_alnum


def _base_slug(title: str) -> str:
    # Same rules as helpers.slugify, computed locally so that make_slugs
    # stays pure (slugify writes to slugify.log, which is a side effect).
    parts = []
    dash = False
    for c in fold_ascii(title.lower()):
        if is_ascii_alnum(c):
            if dash and parts:
                parts.append("-")
            parts.append(c)
            dash = False
        else:
            dash = True
    slug = "".join(parts)
    return slug if slug else "untitled"


def make_slugs(titles: list[str]) -> list[str]:
    used: set[str] = set()
    result: list[str] = []
    for title in titles:
        base = _base_slug(title)
        slug = base
        if slug in used:
            n = 2
            while f"{base}-{n}" in used:
                n += 1
            slug = f"{base}-{n}"
        used.add(slug)
        result.append(slug)
    return result


if __name__ == "__main__":
    assert make_slugs(["Hello, World!"]) == ["hello-world"]
    assert make_slugs(["Café crème", "Cafe Creme"]) == ["cafe-creme", "cafe-creme-2"]
    assert make_slugs(["!!!"]) == ["untitled"]
    assert make_slugs(["a", "A", "a-2", "a"]) == ["a", "a-2", "a-2-2", "a-3"]
    assert make_slugs([]) == []
    assert make_slugs(["", "  "]) == ["untitled", "untitled-2"]
    assert make_slugs(["Crème Brûlée", "creme brulee"]) == ["creme-brulee", "creme-brulee-2"]
