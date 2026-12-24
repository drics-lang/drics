"""CSV lines, fields, whole numbers, padding, checksums. Pure functions only.

The data files are simple CSV: a header line, then one record per line, fields separated by
commas, no quoting. Blank lines and lines starting with ``#`` are ignored.
"""

from shop.model import DataError

DIGITS = "0123456789"


def data_lines(text: str) -> list:
    """The record lines of a CSV text: without the header, blank lines and ``#`` comments."""
    out = []
    for i, raw in enumerate(text.splitlines()):
        line = raw.strip()
        if i == 0 or line == "" or line.startswith("#"):
            continue
        out.append(line)
    return out


def fields(line: str, n: int, what: str) -> list:
    """The ``n`` comma-separated fields of ``line``, trimmed. Raises DataError otherwise."""
    parts = [p.strip() for p in line.split(",")]
    if len(parts) != n:
        raise DataError(f"{what}: expected {n} fields, got {len(parts)}: {line}")
    return parts


def nat(s: str, what: str) -> int:
    """A whole number written with digits only (no sign, no spaces). Raises DataError otherwise."""
    if s == "" or any(c not in DIGITS for c in s):
        raise DataError(f'{what}: not a whole number: "{s}"')
    return int(s)


def yes_no(s: str, what: str) -> bool:
    """``yes`` or ``no``. Raises DataError otherwise."""
    if s == "yes":
        return True
    if s == "no":
        return False
    raise DataError(f'{what}: expected yes or no: "{s}"')


def split_list(s: str, sep: str) -> list:
    """The non-empty, trimmed pieces of ``s`` between ``sep``."""
    return [p.strip() for p in s.split(sep) if p.strip() != ""]


def pad_right(s: str, width: int) -> str:
    """``s`` followed by spaces up to ``width`` characters (never cut)."""
    return s + " " * max(0, width - len(s))


def pad_left(s: str, width: int) -> str:
    """Spaces, then ``s``, up to ``width`` characters (never cut)."""
    return " " * max(0, width - len(s)) + s


def checksum(s: str) -> int:
    """A cheap checksum of a text, used to tell whether a cached file is stale."""
    total = 0
    for i, c in enumerate(s):
        total = (total + (i + 1) * ord(c)) % 1000003
    return total
