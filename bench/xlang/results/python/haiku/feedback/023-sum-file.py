import re

_INT_RE = re.compile(r"[+-]?[0-9]+")


def sum_file(path: str) -> int:  # raises ValueError on error
    try:
        with open(path, "r", encoding="utf-8", newline="") as f:
            text = f.read()
    except (OSError, UnicodeDecodeError):
        raise ValueError("cannot read file")

    total = 0
    for number, raw in enumerate(text.split("\n"), start=1):
        line = raw.strip(" ")
        if line == "":
            continue
        if not _INT_RE.fullmatch(line):
            raise ValueError(f"line {number}: not a number")
        total += int(line)
    return total


if __name__ == "__main__":
    import os
    import tempfile

    def _write(content: str) -> str:
        fd, p = tempfile.mkstemp()
        with os.fdopen(fd, "w", encoding="utf-8", newline="") as f:
            f.write(content)
        return p

    def _expect_error(path: str, message: str) -> None:
        try:
            sum_file(path)
        except ValueError as e:
            assert str(e) == message, (str(e), message)
        else:
            raise AssertionError("expected ValueError")

    p = _write("1\n2\n3\n")
    assert sum_file(p) == 6
    os.remove(p)

    p = _write("  10 \n\n   \n-4\n+5")
    assert sum_file(p) == 11
    os.remove(p)

    p = _write("")
    assert sum_file(p) == 0
    os.remove(p)

    p = _write("1\n\nabc\n3\n")
    _expect_error(p, "line 3: not a number")
    os.remove(p)

    p = _write("1 2\n")
    _expect_error(p, "line 1: not a number")
    os.remove(p)

    _expect_error("/nonexistent/path/xyz.txt", "cannot read file")

    print("all tests passed")
