from helpers import Summary, parse_row


def summarize(lines: list[str]) -> Summary:
    totals: dict[str, int] = {}
    skipped = 0
    for line in lines:
        if not line.strip():
            continue
        r = parse_row(line)
        if r is None:
            skipped += 1
        else:
            totals[r.dept] = totals.get(r.dept, 0) + r.salary
    return Summary(totals, skipped)
