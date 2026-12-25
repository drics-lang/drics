def tail_lines(path: str, n: int) -> list[str]:
    if n < 0:
        raise ValueError("bad count")
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError:
        raise ValueError(f"cannot read {path}")
    if text == "":
        return []
    lines = text.split("\n")
    if text.endswith("\n"):
        lines.pop()
    lines = [l[:-1] if l.endswith("\r") else l for l in lines]
    return lines[len(lines) - n:] if n < len(lines) else lines
