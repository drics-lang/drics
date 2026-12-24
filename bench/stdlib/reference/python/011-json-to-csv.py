import json
import sys


def cell(v):
    if v is None:
        return ""
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float):
        return str(int(v)) if v == int(v) else repr(v)
    if any(c in v for c in ',"\r\n') or v.startswith(" ") or v.endswith(" "):
        return '"' + v.replace('"', '""') + '"'
    return v


def main(argv):
    src, dst = argv
    try:
        with open(src, encoding="utf-8") as f:
            rows = json.load(f)
    except (OSError, ValueError) as e:
        print(e, file=sys.stderr)
        return 1
    if not isinstance(rows, list) or not all(isinstance(r, dict) for r in rows):
        print("not an array of objects", file=sys.stderr)
        return 1
    cols = []
    for n, r in enumerate(rows, 1):
        for k, v in r.items():
            if isinstance(v, (dict, list)):
                print(f"row {n}: {k} is not a scalar", file=sys.stderr)
                return 1
            if k not in cols:
                cols.append(k)
    text = "" if not rows else ",".join(cell(c) for c in cols) + "\n" + "".join(
        ",".join(cell(r.get(c)) for c in cols) + "\n" for r in rows)
    with open(dst, "w", encoding="utf-8", newline="") as f:
        f.write(text)
    print(f"wrote {len(rows)} rows, {len(cols)} columns")
    return 0


sys.exit(main(sys.argv[1:]))
