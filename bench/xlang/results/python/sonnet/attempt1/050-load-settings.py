"""Settings files with ${...} references."""

import os
import re
from typing import Callable

_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def _is_name(text: str) -> bool:
    return _NAME.fullmatch(text) is not None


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


def load_settings(path: str) -> dict[str, str]:
    """Read a settings file and return its expanded settings."""
    try:
        with open(path, encoding="utf-8") as file:
            content = file.read()
    except (OSError, ValueError) as error:
        raise ValueError(f"cannot read {path}") from error

    settings: dict[str, str] = {}

    def lookup(name: str) -> str | None:
        if name in settings:
            return settings[name]
        return os.environ.get(name)

    for number, raw in enumerate(content.splitlines(), start=1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        key, separator, value = line.partition("=")
        if not separator:
            raise ValueError(f"line {number}: missing =")
        key = key.strip()
        if not _is_name(key):
            raise ValueError(f'line {number}: bad key: "{key}"')
        try:
            settings[key] = expand_vars(value.strip(), lookup)
        except ValueError as error:
            raise ValueError(f"line {number}: {error}") from error

    return settings
