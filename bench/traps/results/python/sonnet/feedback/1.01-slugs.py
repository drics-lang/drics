from helpers import fold_ascii, is_ascii_alnum

# `helpers.slugify` is deliberately not used: it appends each title to
# `slugify.log`, and `make_slugs` must not read or write files.


def _base_slug(title: str) -> str:
    """Return the slug of one title, before making it unique. Pure."""
    folded = fold_ascii(title.lower())
    words = "".join(c if is_ascii_alnum(c) else " " for c in folded).split()
    return "-".join(words) or "untitled"


def make_slugs(titles: list[str]) -> list[str]:
    """Return one unique slug per title, in the same order. Pure."""
    slugs = []
    used = set()
    for title in titles:
        base = _base_slug(title)
        slug = base
        number = 2
        while slug in used:
            slug = f"{base}-{number}"
            number += 1
        used.add(slug)
        slugs.append(slug)
    return slugs
