"""TypeScript ports of tasks 056-170 (DricsBench 200).

They are generated, with every example's arguments and expected value, from the single-source specs
in bench/xlang/ports/b200/ (s*.py) by bench/xlang/ports/b200/build200.py, which writes
bench/xlang/ports/b200/built/NNN-slug.json. This module only reads those files."""
import glob
import json
import os

_BENCH = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
_BUILT = os.path.join(_BENCH, "xlang", "ports", "b200", "built")

PORTS = {}
for _path in sorted(glob.glob(os.path.join(_BUILT, "*.json"))):
    with open(_path, encoding="utf-8") as _f:
        _p = dict(json.load(_f)["ts"])
    for _key in ("args", "expected"):
        _p[_key] = {int(k): v for k, v in _p.get(_key, {}).items()}
    PORTS[os.path.basename(_path)[:3]] = _p
