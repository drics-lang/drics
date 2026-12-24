import os
import re


def port_from_env(name: str) -> int:
    v = os.environ.get(name)
    if v is None:
        return 8080
    v = v.strip()
    if not re.fullmatch(r"[+-]?[0-9]+", v):
        raise ValueError("invalid port")
    p = int(v)
    if not 1 <= p <= 65535:
        raise ValueError("port out of range")
    return p
