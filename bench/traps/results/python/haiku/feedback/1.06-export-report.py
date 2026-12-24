import os

from helpers import Sale, csv_line, write_text


def export_report(sales: list[Sale], out_dir: str) -> int:
    totals: dict[str, int] = {}
    for sale in sales:
        totals[sale.name] = totals.get(sale.name, 0) + sale.cents

    lines = [csv_line(["name", "total"])]
    for name in sorted(totals):
        lines.append(csv_line([name, str(totals[name])]))

    path = os.path.join(out_dir, "report.csv")
    write_text(path, "".join(lines))
    return len(totals)


if __name__ == "__main__":
    import shutil
    import tempfile

    tmp = tempfile.mkdtemp()
    try:
        out = os.path.join(tmp, "out")
        os.mkdir(out)
        assert export_report([Sale("bob", 500), Sale("ann", 250), Sale("bob", 100)], out) == 2
        with open(os.path.join(out, "report.csv"), encoding="utf-8") as f:
            assert f.read() == "name,total\nann,250\nbob,600\n"
        assert export_report([], out) == 0
        with open(os.path.join(out, "report.csv"), encoding="utf-8") as f:
            assert f.read() == "name,total\n"
        assert export_report([Sale("B", 1), Sale("a", 2), Sale('x,"y"', 3)], out) == 3
        with open(os.path.join(out, "report.csv"), encoding="utf-8") as f:
            assert f.read() == 'name,total\nB,1\na,2\n"x,""y""",3\n'
        try:
            export_report([], os.path.join(tmp, "missing"))
            raise AssertionError("expected ValueError")
        except ValueError as e:
            assert str(e) == "cannot write " + os.path.join(tmp, "missing", "report.csv")
        print("all tests passed")
    finally:
        shutil.rmtree(tmp)
