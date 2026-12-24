"""Audit lines written to the configured audit log (SHOP_AUDIT), for code that has no Config at
hand. Reads the setting and writes through ``journal``.
"""

from shop import journal, settings


def log_path() -> str:
    """The configured audit log."""
    return settings.get("AUDIT", "audit/audit.log")


def record(kind: str, detail: str) -> None:
    """Append one ``KIND detail`` line to the configured audit log."""
    journal.write(log_path(), kind, detail)


def record_all(kind: str, details) -> None:
    """Append one line of this kind per detail."""
    journal.write_lines(log_path(), [journal.entry(kind, d) for d in details])
