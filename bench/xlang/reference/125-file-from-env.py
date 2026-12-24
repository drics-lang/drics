import os


def sum_from_env(name: str) -> int:
    path = os.environ.get(name)
    if path is None:
        raise ValueError(name + " is not set")
    if path == "":
        raise ValueError(name + " is empty")
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read " + path)
    total = 0
    for n, raw in enumerate(text.split("\n"), 1):
        line = raw.strip(" \t")
        if line == "":
            continue
        body = line[1:] if line.startswith("-") else line
        if body == "" or not all("0" <= c <= "9" for c in body):
            raise ValueError(f"line {n}: not a number")
        total += int(line)
    return total
