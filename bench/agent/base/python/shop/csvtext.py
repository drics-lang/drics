"""Small pure helpers for the CSV data files."""

from __future__ import annotations

import re

_INT = re.compile(r"\s*[+-]?[0-9]+\s*")


def parse_int(text: str) -> int | None:
    """The whole number in ``text`` (surrounding spaces allowed), or None. Pure."""
    if not _INT.fullmatch(text):
        return None
    return int(text)


def data_lines(text: str) -> list[tuple[int, str]]:
    """The data lines of a CSV text: the header and blank lines are dropped. Pure.

    Each item is (line number, text), counting from 1 as an editor does.
    """
    out: list[tuple[int, str]] = []
    for n, line in enumerate(text.splitlines(), start=1):
        if n > 1 and line.strip():
            out.append((n, line))
    return out


def fields(what: str, n: int, line: str, count: int) -> list[str]:
    """The comma-separated fields of ``line``, stripped. Pure.

    Raises ValueError unless there are exactly ``count``.
    """
    parts = [p.strip() for p in line.split(",")]
    if len(parts) != count:
        raise ValueError(f"{what} line {n}: expected {count} fields, got {len(parts)}")
    return parts
