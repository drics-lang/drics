def _is_integer_text(s: str) -> bool:
    """True if s is an optional sign followed by one or more ASCII digits."""
    if s[:1] in ("+", "-"):
        s = s[1:]
    return len(s) > 0 and all(c in "0123456789" for c in s)


def column_total(csv: str, column: str) -> int:  # raises ValueError on error
    if csv.strip() == "":
        raise ValueError("empty input")

    lines = csv.split("\n")
    header = [h.strip() for h in lines[0].split(",")]
    target = column.strip()

    if target not in header:
        raise ValueError("no column " + column)
    idx = header.index(target)

    total = 0
    row_no = 0
    for line in lines[1:]:
        if line.replace(" ", "") == "":
            continue
        row_no += 1
        cells = [c.strip() for c in line.split(",")]
        if idx >= len(cells):
            raise ValueError("row %d: missing value" % row_no)
        cell = cells[idx]
        if not _is_integer_text(cell):
            raise ValueError("row %d: not a number" % row_no)
        total += int(cell)

    return total


if __name__ == "__main__":
    assert column_total('name,qty\napple,3\npear,4', 'qty') == 7
    assert column_total('name,qty\n', 'qty') == 0
    assert column_total('name, qty\napple, 3\n\npear ,  10 \n', 'qty') == 13
    assert column_total('a,b\n1,-2\n+5,0', 'a') == 6

    for bad_csv, bad_col, msg in [
        ("   ", "a", "empty input"),
        ("a,b\n1,2", "c", "no column c"),
        ("a,b\n1\n", "b", "row 1: missing value"),
        ("a,b\n1,2\n3,x", "b", "row 2: not a number"),
        ("a,b\n1,\n", "b", "row 1: not a number"),
    ]:
        try:
            column_total(bad_csv, bad_col)
        except ValueError as e:
            assert str(e) == msg, (str(e), msg)
        else:
            raise AssertionError("expected ValueError: " + msg)
