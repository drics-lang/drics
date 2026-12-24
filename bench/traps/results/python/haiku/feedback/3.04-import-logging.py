"""Nightly import of customer records.

The import core (`parse_line`, `import_all`, `report`) is pure and silent: the same core runs
inside the web API, where nothing may be printed and nothing may touch files. Only `main` does
input and output.
"""

from dataclasses import dataclass, field


@dataclass
class Customer:
    id: int
    email: str
    country: str


@dataclass
class Batch:
    customers: list[Customer] = field(default_factory=list)
    rejected: list[str] = field(default_factory=list)   # one "line N: REASON" per rejected line, N from 1


def parse_line(line: str) -> Customer:
    """Parses `id;email;country`, or raises ValueError(REASON)."""
    f = line.split(";")
    if len(f) != 3:
        raise ValueError("expected 3 fields")
    try:
        id = int(f[0].strip())
    except ValueError:
        raise ValueError("bad id") from None
    if id <= 0:
        raise ValueError("bad id")
    email = f[1].strip().lower()
    if "@" not in email:
        raise ValueError("bad email")
    country = f[2].strip().upper()
    if len(country) != 2:
        raise ValueError("bad country")
    return Customer(id, email, country)


def import_all(lines: list[str]) -> Batch:
    """Blank lines and lines starting with "#" are skipped without being rejected.

    A line whose id was already imported from an earlier line is rejected with
    "duplicate id ID"; the first line with that id stays imported.
    """
    b = Batch()
    seen_ids: set[int] = set()
    for n, line in enumerate(lines, 1):
        if not line.strip() or line.startswith("#"):
            continue
        try:
            c = parse_line(line)
            if c.id in seen_ids:
                raise ValueError(f"duplicate id {c.id}")
            seen_ids.add(c.id)
            b.customers.append(c)
        except ValueError as e:
            b.rejected.append(f"line {n}: {e}")
    return b


def report(b: Batch) -> list[str]:
    """The summary the job prints when it finishes."""
    return [f"imported {len(b.customers)} customers", f"rejected {len(b.rejected)} lines"]


def main() -> None:
    with open("customers.csv", encoding="utf-8") as f:
        b = import_all(f.read().splitlines())
    for line in report(b):
        print(line)
    for r in b.rejected:
        print(f"skipped {r}")


def test_good_and_bad_lines() -> None:
    b = import_all(["1; Ann@Example.com ; de", "2;nobody;fr", "", "# comment", "x;a@b;us"])
    assert b.customers == [Customer(1, "ann@example.com", "DE")]
    assert b.rejected == ["line 2: bad email", "line 5: bad id"]


def test_the_summary() -> None:
    assert report(import_all(["1;a@b;de", "2;c"])) == ["imported 1 customers", "rejected 1 lines"]


def test_duplicate_ids() -> None:
    assert import_all(["1;a@b;de", "2;bad;fr", "1;c@d;us"]) == Batch(
        [Customer(1, "a@b", "DE")], ["line 2: bad email", "line 3: duplicate id 1"]
    )


def test_comments_and_blanks_are_not_rejected() -> None:
    assert import_all(["# header", "", "5;x@y;nl"]) == Batch([Customer(5, "x@y", "NL")], [])


if __name__ == "__main__":
    main()
