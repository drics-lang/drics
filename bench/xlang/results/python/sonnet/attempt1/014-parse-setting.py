from dataclasses import dataclass


@dataclass
class Setting:
    key: str
    value: str


def parse_setting(line: str) -> Setting:  # raises ValueError on error
    key, separator, value = line.partition("=")
    if not separator:
        raise ValueError("missing =")
    key = key.strip()
    if not key:
        raise ValueError("empty key")
    return Setting(key=key, value=value.strip())
