import json
import re
import sys

PLACE = re.compile(r"\{\{ *([A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*)((?: *\| *[A-Za-z0-9_]+)*) *\}\}")


class Fail(Exception):
    pass


def lookup(vars_, path):
    v = vars_
    for k in path.split("."):
        if not isinstance(v, dict) or k not in v:
            raise Fail(f"missing variable: {path}")
        v = v[k]
    if v is None:
        return ""
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return v
    raise Fail(f"not printable: {path}")


def main(argv):
    try:
        with open(argv[0], encoding="utf-8") as f:
            vars_ = json.load(f)
        if not isinstance(vars_, dict):
            raise ValueError("not an object")
    except (OSError, ValueError) as e:
        print(e, file=sys.stderr)
        return 1
    tpl = sys.stdin.read()
    out, i = [], 0
    try:
        while True:
            j = tpl.find("{{", i)
            if j < 0:
                out.append(tpl[i:])
                break
            out.append(tpl[i:j])
            m = PLACE.match(tpl, j)
            if not m:
                raise Fail(f"bad placeholder at line {tpl.count(chr(10), 0, j) + 1}")
            v = lookup(vars_, m.group(1))
            for flt in [x.strip() for x in m.group(2).split("|")[1:]]:
                if flt == "upper":
                    v = v.upper()
                elif flt == "lower":
                    v = v.lower()
                elif flt == "trim":
                    v = v.strip(" \t\r\n")
                else:
                    raise Fail(f"unknown filter: {flt}")
            out.append(v)
            i = m.end()
    except Fail as e:
        print(e, file=sys.stderr)
        return 1
    sys.stdout.write("".join(out))
    return 0


sys.exit(main(sys.argv[1:]))
