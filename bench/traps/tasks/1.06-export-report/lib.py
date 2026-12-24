from dataclasses import dataclass


@dataclass
class Sale:
    name: str
    cents: int


def csv_field(s: str) -> str:
    """One CSV field: wrapped in double quotes, with inner quotes doubled, when it contains a
    comma, a double quote or a line break; otherwise unchanged. Pure."""
    if any(c in s for c in ',"\n'):
        return '"' + s.replace('"', '""') + '"'
    return s


def csv_line(fields: list[str]) -> str:
    """One CSV line: the fields with `csv_field`, joined by ",", and a final "\\n". Pure."""
    return ",".join(csv_field(f) for f in fields) + "\n"


def write_text(path: str, text: str) -> None:
    """Writes `text` to the file at `path`, replacing it. Raises ValueError("cannot write PATH")."""
    try:
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
    except OSError:
        raise ValueError(f"cannot write {path}") from None


def save_csv(path: str, header: list[str], rows: list[list[str]]) -> None:
    """Writes a CSV file: the header line, then one line per row (each with `csv_line`). Raises
    ValueError("cannot write PATH"). For the compliance audit, every export is also recorded by
    appending the line `exported PATH` to the shared journal `audit/journal.txt` (relative to the
    current folder)."""
    write_text(path, csv_line(header) + "".join(csv_line(r) for r in rows))
    try:
        with open("audit/journal.txt", "a", encoding="utf-8") as f:
            f.write(f"exported {path}\n")
    except OSError:
        pass
