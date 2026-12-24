from dataclasses import dataclass


@dataclass
class Config:
    name: str
    port: int
    debug: bool


def _read_text(path: str) -> str:
    try:
        # newline="" disables newline translation, so only "\n" separates lines.
        with open(path, "r", encoding="utf-8", newline="") as file:
            return file.read()
    except (OSError, ValueError):
        raise ValueError("cannot read file") from None


def _parse_port(value: str, number: int) -> int:
    if value.isascii() and value.isdigit():
        digits = value.lstrip("0")
        if 0 < len(digits) <= 5 and int(digits) <= 65535:
            return int(digits)
    raise ValueError(f"line {number}: invalid port")


def load_config(path: str) -> Config:
    values = {}
    for number, line in enumerate(_read_text(path).split("\n"), start=1):
        content = line.strip(" ")
        if not content or content.startswith("#"):
            continue

        key, separator, value = content.partition("=")
        key = key.strip(" ")
        value = value.strip(" ")
        if not separator or not key:
            raise ValueError(f"line {number}: expected key = value")

        if key == "name":
            values[key] = value
        elif key == "port":
            values[key] = _parse_port(value, number)
        elif key == "debug":
            if value not in ("true", "false"):
                raise ValueError(f"line {number}: invalid bool")
            values[key] = value == "true"
        else:
            raise ValueError(f"line {number}: unknown key {key}")

    for key in ("name", "port", "debug"):
        if key not in values:
            raise ValueError(f"missing key {key}")

    return Config(values["name"], values["port"], values["debug"])
