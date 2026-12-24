from dataclasses import dataclass


@dataclass
class Config:
    name: str
    port: int
    debug: bool


def _parse_port(value: str):
    """Return the port as an int, or None if it is not valid."""
    if not (value.isascii() and value.isdigit()):
        return None
    digits = value.lstrip("0")
    # The length check also avoids converting absurdly long digit strings.
    if not digits or len(digits) > 5:
        return None
    port = int(digits)
    return port if port <= 65535 else None


def load_config(path: str) -> Config:  # raises ValueError on error
    try:
        # newline="\n" disables translation, so only "\n" separates lines.
        with open(path, "r", encoding="utf-8", newline="\n") as f:
            text = f.read()
    except (OSError, ValueError):
        # ValueError covers undecodable content and invalid paths.
        raise ValueError("cannot read file") from None

    values = {}
    for number, raw in enumerate(text.split("\n"), start=1):
        line = raw.strip(" ")
        if not line or line.startswith("#"):
            continue

        key, sep, value = line.partition("=")
        key = key.strip(" ")
        value = value.strip(" ")
        if not sep or not key:
            raise ValueError(f"line {number}: expected key = value")

        if key == "name":
            values["name"] = value
        elif key == "port":
            port = _parse_port(value)
            if port is None:
                raise ValueError(f"line {number}: invalid port")
            values["port"] = port
        elif key == "debug":
            if value not in ("true", "false"):
                raise ValueError(f"line {number}: invalid bool")
            values["debug"] = value == "true"
        else:
            raise ValueError(f"line {number}: unknown key {key}")

    for key in ("name", "port", "debug"):
        if key not in values:
            raise ValueError(f"missing key {key}")

    return Config(
        name=values["name"],
        port=values["port"],
        debug=values["debug"],
    )
