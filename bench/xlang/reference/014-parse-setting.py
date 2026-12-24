from dataclasses import dataclass


@dataclass
class Setting:
    key: str
    value: str


def parse_setting(line: str) -> Setting:
    if "=" not in line:
        raise ValueError("missing =")
    k, _, v = line.partition("=")
    if k.strip(" ") == "":
        raise ValueError("empty key")
    return Setting(k.strip(" "), v.strip(" "))
