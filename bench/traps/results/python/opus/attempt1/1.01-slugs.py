from helpers import fold_ascii, is_ascii_alnum


def _base_slug(title: str) -> str:
    """Pure slug of one title, or "untitled" if nothing is left.

    helpers.slugify is deliberately not used: it appends to a log file,
    and make_slugs must be pure.
    """
    folded = fold_ascii(title.lower())
    spaced = "".join(c if is_ascii_alnum(c) else " " for c in folded)
    return "-".join(spaced.split()) or "untitled"


def make_slugs(titles: list[str]) -> list[str]:
    """Turns titles into URL slugs, unique within the list, in the same order."""
    used: set[str] = set()
    # Next suffix to try per base; slugs are never freed, so it only grows.
    next_suffix: dict[str, int] = {}
    result: list[str] = []
    for title in titles:
        base = _base_slug(title)
        slug = base
        if slug in used:
            n = next_suffix.get(base, 2)
            while f"{base}-{n}" in used:
                n += 1
            slug = f"{base}-{n}"
            next_suffix[base] = n + 1
        used.add(slug)
        result.append(slug)
    return result


if __name__ == "__main__":
    assert make_slugs([]) == []
    assert make_slugs(["Hello, World!"]) == ["hello-world"]
    assert make_slugs(["Café crème", "Cafe Creme"]) == ["cafe-creme", "cafe-creme-2"]
    assert make_slugs(["!!!"]) == ["untitled"]
    assert make_slugs(["", "Untitled", "?"]) == ["untitled", "untitled-2", "untitled-3"]
    assert make_slugs(["a", "a-2", "a", "a"]) == ["a", "a-2", "a-3", "a-4"]
    assert make_slugs(["a", "a", "a-2"]) == ["a", "a-2", "a-2-2"]
