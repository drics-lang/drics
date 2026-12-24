FOLD_FROM = "àáâãäåçèéêëìíîïñòóôõöùúûüýÿ"
FOLD_TO = "aaaaaaceeeeiiiinooooouuuuyy"


def fold_ascii(s: str) -> str:
    """Folds the lowercase accented Latin letters (à á â ã ä å ç è é ê ë ì í î ï ñ ò ó ô õ ö ù ú û ü
    ý ÿ) to their ASCII base letter. Every other character is returned unchanged. Pure."""
    out = []
    for c in s:
        i = FOLD_FROM.find(c)
        out.append(FOLD_TO[i] if i >= 0 else c)
    return "".join(out)


def is_ascii_alnum(c: str) -> bool:
    """True when `c` (one character) is an ASCII letter a-z or A-Z, or a digit 0-9. Pure."""
    n = ord(c)
    return 48 <= n <= 57 or 65 <= n <= 90 or 97 <= n <= 122


def slugify(title: str) -> str:
    """Turns one title into a slug: lowercases it, folds accents with `fold_ascii`, replaces every
    run of characters that are not ASCII letters or digits with one "-", and trims "-" from both
    ends. It may return "". It also appends the title to the CMS usage log `slugify.log` in the
    current folder, which feeds the analytics dashboard."""
    slug, dash = "", False
    for c in fold_ascii(title.lower()):
        if is_ascii_alnum(c):
            if dash and slug:
                slug += "-"
            slug += c
            dash = False
        else:
            dash = True
    try:
        with open("slugify.log", "a", encoding="utf-8") as f:
            f.write(title + "\n")
    except OSError:
        pass
    return slug
