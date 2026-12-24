import os
import re


def port_from_env(name: str) -> int:  # raises ValueError on error
    value = os.environ.get(name)
    if value is None:
        return 8080
    text = value.strip(" ")
    if not re.fullmatch(r"[+-]?[0-9]+", text):
        raise ValueError("invalid port")
    negative = text[0] == "-"
    digits = text.lstrip("+-").lstrip("0")
    # Check the length first so that huge inputs never hit int()'s digit limit.
    if negative or not digits or len(digits) > 5 or int(digits) > 65535:
        raise ValueError("port out of range")
    return int(digits)
