from helpers import Sale, csv_line, write_text


def export_report(sales: list[Sale], out_dir: str) -> int:
    totals: dict[str, int] = {}
    for s in sales:
        totals[s.name] = totals.get(s.name, 0) + s.cents
    text = csv_line(["name", "total"]) + "".join(csv_line([n, str(totals[n])]) for n in sorted(totals))
    write_text(out_dir + "/report.csv", text)
    return len(totals)
