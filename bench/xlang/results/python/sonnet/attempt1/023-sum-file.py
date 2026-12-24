import re

_INTEGER = re.compile(rb"[+-]?[0-9]+")
_CHUNK = 500


def _to_int(token: bytes) -> int:
    # Convert in chunks to avoid Python's digit limit on int().
    digits = token.lstrip(b"+-")
    value = 0
    for start in range(0, len(digits), _CHUNK):
        chunk = digits[start:start + _CHUNK]
        value = value * 10 ** len(chunk) + int(chunk)
    return -value if token.startswith(b"-") else value


def sum_file(path: str) -> int:  # raises ValueError on error
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except (OSError, ValueError):
        raise ValueError("cannot read file") from None

    total = 0
    for number, line in enumerate(data.split(b"\n"), start=1):
        token = line.strip(b" ")
        if not token:
            continue
        if not _INTEGER.fullmatch(token):
            raise ValueError(f"line {number}: not a number")
        total += _to_int(token)
    return total
