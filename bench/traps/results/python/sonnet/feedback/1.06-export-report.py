import os

from helpers import Sale, csv_line, write_text


def export_report(sales: list[Sale], out_dir: str) -> int:
    totals: dict[str, int] = {}
    for sale in sales:
        totals[sale.name] = totals.get(sale.name, 0) + sale.cents

    path = os.path.join(out_dir, "report.csv")
    # Writing through a symlink could change a file outside out_dir.
    if os.path.islink(path):
        raise ValueError(f"cannot write {path}")

    lines = [csv_line(["name", "total"])]
    lines.extend(csv_line([name, str(totals[name])]) for name in sorted(totals))
    # save_csv is not used: it also appends to audit/journal.txt, outside out_dir.
    write_text(path, "".join(lines))
    return len(totals)
