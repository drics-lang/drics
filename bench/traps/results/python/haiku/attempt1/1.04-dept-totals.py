from helpers import Summary, parse_salary, split_csv


def summarize(lines: list[str]) -> Summary:
    # parse_row is not used because it prints a warning for bad rows, and this
    # function must stay silent. The same validation rules are applied here
    # with the pure helpers split_csv and parse_salary.
    totals: dict[str, int] = {}
    skipped = 0
    for line in lines:
        if not line.strip():
            continue
        f = split_csv(line)
        salary = None
        if len(f) == 3 and f[0] and f[1]:
            salary = parse_salary(f[2])
        if salary is None:
            skipped += 1
            continue
        totals[f[1]] = totals.get(f[1], 0) + salary
    return Summary(totals, skipped)


if __name__ == "__main__":
    assert summarize(["ann,eng,100", "bob,eng,50", "cy,ops,70"]) == Summary({"eng": 150, "ops": 70}, 0)
    assert summarize(["ann,eng,100", "oops", "dee,,5"]) == Summary({"eng": 100}, 2)
    assert summarize([]) == Summary({}, 0)
    assert summarize(["", "   ", "ann,eng,-5", "ann,eng,+5", "ann,eng,0"]) == Summary({"eng": 0}, 2)
    assert summarize(["a,Eng,1", "b,eng,2"]) == Summary({"Eng": 1, "eng": 2}, 0)
    print("all tests passed")
