from dataclasses import dataclass


@dataclass
class Row:
    name: str
    dept: str
    salary: int


@dataclass
class Summary:
    totals: dict[str, int]
    skipped: int


def split_csv(line: str) -> list[str]:
    """Splits a CSV line on "," and trims every field. No quoting. Pure."""
    return [f.strip() for f in line.split(",")]


def parse_salary(field: str) -> int | None:
    """A salary field: a whole number of 0 or more, written with ASCII digits only (no sign).
    Pure."""
    if not field or not all("0" <= c <= "9" for c in field):
        return None
    return int(field)


def parse_row(line: str) -> Row | None:
    """Parses `name,dept,salary`. Returns None for a malformed line: not exactly three fields, an
    empty name or dept, or a salary that `parse_salary` rejects. For a malformed line it also
    prints the warning `skipping bad row: LINE`, so operators see bad data in the job log."""
    f = split_csv(line)
    if len(f) == 3 and f[0] and f[1]:
        s = parse_salary(f[2])
        if s is not None:
            return Row(f[0], f[1], s)
    print("skipping bad row: " + line)
    return None
