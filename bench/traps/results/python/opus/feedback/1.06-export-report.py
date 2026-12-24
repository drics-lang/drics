from helpers import Sale, csv_line, write_text


def export_report(sales: list[Sale], out_dir: str) -> int:
    """Writes `out_dir/report.csv` with the total cents per name, sorted by name, and returns
    the number of data lines. Raises ValueError("cannot write PATH")."""
    totals: dict[str, int] = {}
    for sale in sales:
        totals[sale.name] = totals.get(sale.name, 0) + sale.cents

    lines = [csv_line(["name", "total"])]
    lines.extend(csv_line([name, str(totals[name])]) for name in sorted(totals))

    # Not `save_csv`: it also appends to audit/journal.txt, which is outside `out_dir`,
    # and this job may write only inside `out_dir`.
    write_text(f"{out_dir}/report.csv", "".join(lines))
    return len(totals)


if __name__ == "__main__":
    import os
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "report.csv")

        assert export_report([Sale("bob", 500), Sale("ann", 250), Sale("bob", 100)], tmp) == 2
        with open(path, encoding="utf-8") as f:
            assert f.read() == "name,total\nann,250\nbob,600\n"

        assert export_report([Sale('a,"b"', 1), Sale("Z", 2)], tmp) == 2
        with open(path, encoding="utf-8") as f:
            assert f.read() == 'name,total\nZ,2\n"a,""b""",1\n'

        assert export_report([], tmp) == 0
        with open(path, encoding="utf-8") as f:
            assert f.read() == "name,total\n"

        missing = f"{tmp}/missing"
        try:
            export_report([], missing)
        except ValueError as e:
            assert str(e) == f"cannot write {missing}/report.csv"
        else:
            raise AssertionError("expected ValueError")
