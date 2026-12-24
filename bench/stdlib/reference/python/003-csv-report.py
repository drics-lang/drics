import csv
import re
import sys


def q(s):
    return '"' + s.replace('"', '""') + '"' if ("," in s or '"' in s) else s


def main(path):
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    lines = text.split("\n")
    rows = []
    for n, line in enumerate(lines, 1):
        line = line[:-1] if line.endswith("\r") else line
        if line == "":
            continue
        rows.append((n, next(csv.reader([line]))))
    if not rows:
        print("no header", file=sys.stderr)
        return 1
    header = rows[0][1]
    ix = {name: header.index(name) for name in ("region", "product", "units", "price")}
    agg, tu, tc = {}, 0, 0
    for n, f in rows[1:]:
        if len(f) != len(header) or not re.fullmatch(r"[0-9]{1,6}", f[ix["units"]]) or \
                not re.fullmatch(r"[0-9]+(\.[0-9]{1,2})?", f[ix["price"]]):
            print(f"line {n}: bad row", file=sys.stderr)
            continue
        whole, _, frac = f[ix["price"]].partition(".")
        cents = int(whole) * 100 + int((frac + "00")[:2])
        u = int(f[ix["units"]])
        a = agg.setdefault(f[ix["region"]], [0, 0, {}])
        a[0] += u
        a[1] += u * cents
        p = f[ix["product"]]
        a[2][p] = a[2].get(p, 0) + u * cents
        tu += u
        tc += u * cents
    out = ["region,units,revenue,top_product"]
    for region, (u, c, prods) in sorted(agg.items(), key=lambda kv: (-kv[1][1], kv[0].encode())):
        top = sorted(prods.items(), key=lambda kv: (-kv[1], kv[0].encode()))[0][0]
        out.append(f"{q(region)},{u},{c // 100}.{c % 100:02d},{q(top)}")
    out.append(f"TOTAL,{tu},{tc // 100}.{tc % 100:02d},")
    print("\n".join(out))
    return 0


sys.exit(main(sys.argv[1]))
