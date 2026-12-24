from helpers import Sale, save_csv


def export_report(sales: list[Sale], out_dir: str) -> int:
    totals: dict[str, int] = {}
    for s in sales:
        totals[s.name] = totals.get(s.name, 0) + s.cents
    rows = [[n, str(totals[n])] for n in sorted(totals)]
    save_csv(out_dir + "/report.csv", ["name", "total"], rows)
    return len(rows)
