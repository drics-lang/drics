import re

_INTEGER = re.compile(rb"[+-]?[0-9]+")
_CHUNK = 4000  # stays below Python's default int/str conversion digit limit


def _to_int(text: bytes) -> int:
    """Convert validated integer text, with no limit on the number of digits."""
    if len(text) <= _CHUNK:
        return int(text)
    negative = text[:1] == b"-"
    digits = text.lstrip(b"+-")
    value = 0
    for i in range(0, len(digits), _CHUNK):
        part = digits[i:i + _CHUNK]
        value = value * 10 ** len(part) + int(part)
    return -value if negative else value


def sum_file(path: str) -> int:  # raises ValueError on error
    try:
        with open(path, "rb") as f:
            data = f.read()
    except (OSError, ValueError):
        raise ValueError("cannot read file") from None

    total = 0
    # Work on bytes so that only "\n" separates lines and undecodable
    # content is reported as "not a number" on its own line.
    for number, line in enumerate(data.split(b"\n"), start=1):
        text = line.strip()
        if not text:
            continue
        if _INTEGER.fullmatch(text) is None:
            raise ValueError(f"line {number}: not a number")
        total += _to_int(text)
    return total


if __name__ == "__main__":
    import os
    import tempfile

    def check(content: bytes):
        fd, name = tempfile.mkstemp()
        try:
            with os.fdopen(fd, "wb") as f:
                f.write(content)
            try:
                return sum_file(name)
            except ValueError as e:
                return str(e)
        finally:
            os.remove(name)

    assert check(b"") == 0
    assert check(b"1\n2\n3\n") == 6
    assert check(b" +5 \n\n  -7\n") == -2
    assert check(b"1\n\nabc\nxyz\n") == "line 3: not a number"
    assert check(b"1_000\n") == "line 1: not a number"
    assert check(b"1 2\n") == "line 1: not a number"
    assert check(b"1\n\xff\n") == "line 2: not a number"
    assert check(b"-1" + b"0" * 5000) == -(10 ** 5000)
    try:
        sum_file("/no/such/file")
    except ValueError as e:
        assert str(e) == "cannot read file"
    else:
        raise AssertionError("expected ValueError")
    print("ok")
