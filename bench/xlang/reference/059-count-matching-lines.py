def count_matching(path: str, word: str) -> int:
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read " + path)
    if text == "":
        return 0
    lines = text.split("\n")
    if text.endswith("\n"):
        lines.pop()
    return sum(1 for line in lines if word in line)
