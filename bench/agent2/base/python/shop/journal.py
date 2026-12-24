"""Audit lines with a kind: ``KIND detail``. Writes the audit log through ``audit``."""

from shop import audit


def entry(kind: str, detail: str) -> str:
    """The text of one journal line."""
    return f"{kind} {detail}"


def write(path: str, kind: str, detail: str) -> None:
    """Append one ``KIND detail`` line to the audit log at ``path``."""
    audit.append_line(path, entry(kind, detail))


def write_lines(path: str, lines) -> None:
    """Append finished lines to the audit log at ``path``."""
    audit.append_lines(path, lines)


def count(path: str, kind: str) -> int:
    """How many lines of this kind the audit log at ``path`` holds."""
    return sum(1 for line in audit.read_log(path).splitlines() if line.startswith(kind + " "))
