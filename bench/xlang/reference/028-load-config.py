import re
from dataclasses import dataclass


@dataclass
class Config:
    name: str
    port: int
    debug: bool


def load_config(path: str) -> Config:
    try:
        with open(path) as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read file")
    vals = {}
    for n, line in enumerate(text.split("\n"), 1):
        s = line.strip()
        if s == "" or s.startswith("#"):
            continue
        if "=" not in s:
            raise ValueError(f"line {n}: expected key = value")
        k, _, v = s.partition("=")
        k, v = k.strip(), v.strip()
        if k == "":
            raise ValueError(f"line {n}: expected key = value")
        if k not in ("name", "port", "debug"):
            raise ValueError(f"line {n}: unknown key {k}")
        if k == "port":
            if not re.fullmatch(r"[+-]?[0-9]+", v) or not 1 <= int(v) <= 65535:
                raise ValueError(f"line {n}: invalid port")
            vals[k] = int(v)
        elif k == "debug":
            if v not in ("true", "false"):
                raise ValueError(f"line {n}: invalid bool")
            vals[k] = v == "true"
        else:
            vals[k] = v
    for k in ("name", "port", "debug"):
        if k not in vals:
            raise ValueError(f"missing key {k}")
    return Config(vals["name"], vals["port"], vals["debug"])
