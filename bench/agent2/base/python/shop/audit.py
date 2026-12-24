"""Appending lines to the audit log. Writes files."""

from shop.model import DataError


def append_lines(path: str, lines) -> None:
    """Append each line, with a newline, to the file at ``path`` (created if missing)."""
    lines = list(lines)
    if not lines:
        return
    try:
        with open(path, "a", encoding="utf-8") as f:
            for line in lines:
                f.write(line + "\n")
    except OSError:
        raise DataError(f"cannot write {path}") from None


def append_line(path: str, line: str) -> None:
    """Append one line to the file at ``path``."""
    append_lines(path, [line])


def read_log(path: str) -> str:
    """The audit log's text, or "" if there is none yet."""
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        return ""
