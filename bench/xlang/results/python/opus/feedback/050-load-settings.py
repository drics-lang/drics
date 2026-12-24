import os
import re
from typing import Callable

_NAME_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def _is_name(name: str) -> bool:
    return _NAME_RE.fullmatch(name) is not None


def expand_vars(text: str, lookup: Callable[[str], str | None]) -> str:
    """Replace $$ and ${NAME} in text, scanning once from left to right."""
    parts: list[str] = []
    pos = 0
    while True:
        dollar = text.find("$", pos)
        if dollar < 0:
            parts.append(text[pos:])
            return "".join(parts)
        parts.append(text[pos:dollar])
        following = text[dollar + 1:dollar + 2]
        if following == "$":
            parts.append("$")
            pos = dollar + 2
        elif following == "{":
            end = text.find("}", dollar + 2)
            if end < 0:
                raise ValueError(f"unclosed ${{ at {dollar}")
            name = text[dollar + 2:end]
            if not _is_name(name):
                raise ValueError(f'bad variable name: "{name}"')
            value = lookup(name)
            if value is None:
                raise ValueError(f"undefined variable: {name}")
            parts.append(value)
            pos = end + 1
        else:
            parts.append("$")
            pos = dollar + 1


def _split_setting(line: str) -> tuple[str, str]:
    """Split a trimmed, non-comment line into its key and unexpanded value."""
    key, sep, value = line.partition("=")
    if not sep:
        raise ValueError("missing =")
    key = key.strip()
    if not _is_name(key):
        raise ValueError(f'bad key: "{key}"')
    return key, value.strip()


def _parse_settings(
    text: str, fallback: Callable[[str], str | None]
) -> dict[str, str]:
    """Parse settings text; names not defined earlier are passed to fallback."""
    settings: dict[str, str] = {}

    def lookup(name: str) -> str | None:
        if name in settings:
            return settings[name]
        return fallback(name)

    for number, raw in enumerate(text.splitlines(), start=1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        try:
            key, value = _split_setting(line)
            settings[key] = expand_vars(value, lookup)
        except ValueError as exc:
            raise ValueError(f"line {number}: {exc}") from exc
    return settings


def load_settings(path: str) -> dict[str, str]:
    """Read a settings file, expanding references to settings and environment."""
    try:
        with open(path, encoding="utf-8", newline="") as file:
            text = file.read()
    except (OSError, ValueError) as exc:  # ValueError covers undecodable text
        raise ValueError(f"cannot read {path}") from exc
    return _parse_settings(text, os.environ.get)


if __name__ == "__main__":
    assert (
        expand_vars(
            "cost: $$5, home: ${HOME}, $x",
            lambda n: "/h" if n == "HOME" else None,
        )
        == "cost: $5, home: /h, $x"
    )
    assert _parse_settings("a = 1\na = ${a}${B}\nc=", {"B": "$$"}.get) == {
        "a": "1$$",
        "c": "",
    }
    try:
        _parse_settings("a = 1\nb = ${a}${missing}", lambda n: None)
    except ValueError as exc:
        assert str(exc) == "line 2: undefined variable: missing"
    else:
        raise AssertionError("expected ValueError")
    print("ok")
