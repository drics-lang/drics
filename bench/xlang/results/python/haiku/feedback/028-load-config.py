import re
from dataclasses import dataclass


@dataclass
class Config:
    name: str
    port: int
    debug: bool


_KEYS = ("name", "port", "debug")
_DIGITS_RE = re.compile(r"[0-9]+")


def _parse_port(value: str, lineno: int) -> int:
    if not _DIGITS_RE.fullmatch(value):
        raise ValueError(f"line {lineno}: invalid port")
    port = int(value)
    if not 1 <= port <= 65535:
        raise ValueError(f"line {lineno}: invalid port")
    return port


def _parse_bool(value: str, lineno: int) -> bool:
    if value == "true":
        return True
    if value == "false":
        return False
    raise ValueError(f"line {lineno}: invalid bool")


def load_config(path: str) -> Config:  # raises ValueError on error
    try:
        with open(path, "r", encoding="utf-8", newline="") as f:
            text = f.read()
    except (OSError, UnicodeError):
        raise ValueError("cannot read file")

    values = {}
    for lineno, raw in enumerate(text.split("\n"), start=1):
        line = raw.strip(" ")
        if line == "" or line.startswith("#"):
            continue

        if "=" not in raw:
            raise ValueError(f"line {lineno}: expected key = value")
        key, value = raw.split("=", 1)
        key = key.strip(" ")
        value = value.strip(" ")
        if key == "":
            raise ValueError(f"line {lineno}: expected key = value")

        if key not in _KEYS:
            raise ValueError(f"line {lineno}: unknown key {key}")

        if key == "port":
            values[key] = _parse_port(value, lineno)
        elif key == "debug":
            values[key] = _parse_bool(value, lineno)
        else:
            values[key] = value

    for key in _KEYS:
        if key not in values:
            raise ValueError(f"missing key {key}")

    return Config(name=values["name"], port=values["port"], debug=values["debug"])


if __name__ == "__main__":
    import os
    import tempfile

    def _run(content: str):
        fd, p = tempfile.mkstemp(suffix=".cfg")
        with os.fdopen(fd, "w", encoding="utf-8", newline="") as f:
            f.write(content)
        try:
            return load_config(p)
        finally:
            os.remove(p)

    assert _run("name = app\nport = 8080\ndebug = true\n") == Config("app", 8080, True)
    assert _run("# c\n\n  name=x = y\nport= 1 \ndebug =false") == Config("x = y", 1, False)
    assert _run("port=2\nname=a\ndebug=false\nport=3\n") == Config("a", 3, False)

    for bad, msg in [
        ("name=a\nport=0\ndebug=true\n", "line 2: invalid port"),
        ("name=a\nport=65536\ndebug=true\n", "line 2: invalid port"),
        ("name=a\nport=80\ndebug=yes\n", "line 3: invalid bool"),
        ("name=a\nfoo=1\n", "line 2: unknown key foo"),
        ("name=a\n= 1\n", "line 2: expected key = value"),
        ("name=a\nport=80\n", "missing key debug"),
        ("port=80\ndebug=true\n", "missing key name"),
    ]:
        try:
            _run(bad)
        except ValueError as e:
            assert str(e) == msg, (str(e), msg)
        else:
            raise AssertionError("expected ValueError: " + msg)

    try:
        load_config("/nonexistent/path/config.cfg")
    except ValueError as e:
        assert str(e) == "cannot read file"
    else:
        raise AssertionError("expected ValueError: cannot read file")

    print("all tests passed")
