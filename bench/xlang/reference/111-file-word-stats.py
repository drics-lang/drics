from dataclasses import dataclass


@dataclass
class TextStats:
    lines: int
    words: int
    chars: int


def file_stats(path: str) -> TextStats:
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read " + path)
    lines = 0 if text == "" else text.count("\n") + (0 if text.endswith("\n") else 1)
    words = 0
    inside = False
    for c in text:
        if c in " \t\n\r":
            inside = False
        elif not inside:
            inside = True
            words += 1
    return TextStats(lines, words, len(text))
