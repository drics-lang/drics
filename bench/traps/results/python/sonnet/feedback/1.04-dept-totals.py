from helpers import Summary, parse_salary, split_csv


def summarize(lines: list[str]) -> Summary:
    """Totals salaries per department and counts malformed lines. Pure and silent."""
    totals: dict[str, int] = {}
    skipped = 0
    for line in lines:
        if not line.strip():
            continue
        # parse_row is not used because it prints a warning for malformed lines.
        # The same rules are applied here with the library's pure functions.
        fields = split_csv(line)
        if len(fields) == 3 and fields[0] and fields[1]:
            salary = parse_salary(fields[2])
            if salary is not None:
                dept = fields[1]
                totals[dept] = totals.get(dept, 0) + salary
                continue
        skipped += 1
    return Summary(totals, skipped)
