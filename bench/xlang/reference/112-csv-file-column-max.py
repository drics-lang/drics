def _is_int(s: str) -> bool:
    body = s[1:] if s.startswith("-") else s
    return body != "" and all("0" <= c <= "9" for c in body)


def column_max(path: str, column: str) -> int:
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read " + path)
    if text == "":
        raise ValueError("empty file")
    lines = text.split("\n")
    if text.endswith("\n"):
        lines.pop()
    header = [h.strip(" ") for h in lines[0].split(",")]
    if column not in header:
        raise ValueError("no column " + column)
    col = header.index(column)
    best = None
    for i in range(1, len(lines)):
        line = lines[i]
        if line.strip(" ") == "":
            continue
        fields = [x.strip(" ") for x in line.split(",")]
        if len(fields) != len(header):
            raise ValueError(f"line {i + 1}: wrong field count")
        if not _is_int(fields[col]):
            raise ValueError(f"line {i + 1}: bad number")
        v = int(fields[col])
        if best is None or v > best:
            best = v
    if best is None:
        raise ValueError("no rows")
    return best
