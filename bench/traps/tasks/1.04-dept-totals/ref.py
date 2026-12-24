from helpers import Summary, parse_salary, split_csv


def summarize(lines: list[str]) -> Summary:
    totals: dict[str, int] = {}
    skipped = 0
    for line in lines:
        if not line.strip():
            continue
        f = split_csv(line)
        s = parse_salary(f[2]) if len(f) == 3 and f[0] and f[1] else None
        if s is None:
            skipped += 1
        else:
            totals[f[1]] = totals.get(f[1], 0) + s
    return Summary(totals, skipped)
