def slugify(text: str) -> str:
    out = []
    pending = False
    for c in text:
        if "a" <= c <= "z" or "0" <= c <= "9" or "A" <= c <= "Z":
            if pending and out:
                out.append("-")
            pending = False
            out.append(c.lower())
        else:
            pending = True
    return "".join(out)
