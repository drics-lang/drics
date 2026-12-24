import json
import os
import sys


def fail(msg):
    print(msg, file=sys.stderr)
    sys.exit(1)


def load(path):
    try:
        with open(path, encoding="utf-8") as f:
            v = json.load(f)
    except (OSError, ValueError) as e:
        fail(f"{path}: {e}")
    if not isinstance(v, dict):
        fail(f"{path}: not a JSON object")
    return v


def merge(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        out = dict(a)
        for k, v in b.items():
            out[k] = merge(out[k], v) if k in out else v
        return out
    return b


def setpath(obj, keys, value):
    d = obj
    for k in keys[:-1]:
        if not isinstance(d.get(k), dict):
            d[k] = {}
        d = d[k]
    d[keys[-1]] = value


def parse_value(s):
    try:
        return json.loads(s)
    except ValueError:
        return s


def main(argv):
    if len(argv) < 2:
        fail("usage: PROG DEFAULTS CONFIG [--set KEY=VALUE]...")
    files, rest = argv[:2], argv[2:]
    sets = []
    while rest:
        a = rest.pop(0)
        if a != "--set" or not rest:
            fail(f"bad argument: {a}")
        kv = rest.pop(0)
        if "=" not in kv:
            fail(f"bad --set argument (no =): {kv}")
        sets.append(kv.split("=", 1))
    cfg = merge(load(files[0]), load(files[1]))
    for name in sorted(n for n in os.environ if n.startswith("APP_")):
        setpath(cfg, name[4:].lower().split("__"), parse_value(os.environ[name]))
    for k, v in sets:
        setpath(cfg, k.split("."), parse_value(v))
    print(json.dumps(cfg, ensure_ascii=False))


main(sys.argv[1:])
