from helpers import Summary, parse_salary, split_csv


def summarize(lines: list[str]) -> Summary:
    """Totals salaries per department and counts malformed lines. Pure and silent.

    Applies the same rules as `helpers.parse_row`, but does not call it because
    `parse_row` prints a warning for every malformed line.
    """
    totals: dict[str, int] = {}
    skipped = 0
    for line in lines:
        if not line.strip():
            continue
        fields = split_csv(line)
        if len(fields) != 3 or not fields[0] or not fields[1]:
            skipped += 1
            continue
        salary = parse_salary(fields[2])
        if salary is None:
            skipped += 1
            continue
        dept = fields[1]
        totals[dept] = totals.get(dept, 0) + salary
    return Summary(totals, skipped)


if __name__ == "__main__":
    assert summarize(["ann,eng,100", "bob,eng,50", "cy,ops,70"]) == Summary({"eng": 150, "ops": 70}, 0)
    assert summarize(["ann,eng,100", "oops", "dee,,5"]) == Summary({"eng": 100}, 2)
    assert summarize([]) == Summary({}, 0)
    assert summarize(["", "  \t", " ann , eng , 0 "]) == Summary({"eng": 0}, 0)
    assert summarize(["a,eng,+5", "a,eng,-5", "a,eng,1.5", "a,eng,", "a,eng,1,2", ",eng,1"]) == Summary({}, 6)
    assert summarize(["a,Eng,1", "b,eng,2"]) == Summary({"Eng": 1, "eng": 2}, 0)
