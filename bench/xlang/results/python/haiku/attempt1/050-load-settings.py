from __future__ import annotations

import os
from typing import Callable

_NAME_CHARS = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_")


def _is_valid_name(name: str) -> bool:
    if not name:
        return False
    if name[0].isdigit() and name[0] in "0123456789":
        return False
    return all(ch in _NAME_CHARS for ch in name)


def expand_vars(text: str, lookup: Callable[[str], str | None]) -> str:
    out: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c != "$":
            out.append(c)
            i += 1
            continue
        nxt = text[i + 1] if i + 1 < n else ""
        if nxt == "$":
            out.append("$")
            i += 2
            continue
        if nxt == "{":
            close = text.find("}", i + 2)
            if close == -1:
                raise ValueError(f"unclosed ${{ at {i}")
            name = text[i + 2:close]
            if not _is_valid_name(name):
                raise ValueError(f'bad variable name: "{name}"')
            value = lookup(name)
            if value is None:
                raise ValueError(f"undefined variable: {name}")
            out.append(value)
            i = close + 1
            continue
        out.append("$")
        i += 1
    return "".join(out)


def load_settings(path: str) -> dict[str, str]:
    try:
        with open(path, "r", encoding="utf-8") as f:
            content = f.read()
    except (OSError, UnicodeDecodeError):
        raise ValueError(f"cannot read {path}")

    settings: dict[str, str] = {}

    def lookup(name: str) -> str | None:
        if name in settings:
            return settings[name]
        return os.environ.get(name)

    for lineno, raw in enumerate(content.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if "=" not in line:
            raise ValueError(f"line {lineno}: missing =")
        key_part, _, value_part = line.partition("=")
        key = key_part.strip()
        if not _is_valid_name(key):
            raise ValueError(f'line {lineno}: bad key: "{key}"')
        value = value_part.strip()
        try:
            expanded = expand_vars(value, lookup)
        except ValueError as exc:
            raise ValueError(f"line {lineno}: {exc}")
        settings[key] = expanded

    return settings


if __name__ == "__main__":
    _env = {"HOME": "/h"}
    assert expand_vars("cost: $$5, home: ${HOME}, $x", lambda n: _env.get(n)) == "cost: $5, home: /h, $x"
    assert expand_vars("$5 or $5", lambda n: None) == "$5 or $5"
    try:
        expand_vars("${a", lambda n: None)
    except ValueError as e:
        assert str(e) == "unclosed ${ at 0"
    try:
        expand_vars("${1a}", lambda n: None)
    except ValueError as e:
        assert str(e) == 'bad variable name: "1a"'
    try:
        expand_vars("${zz}", lambda n: None)
    except ValueError as e:
        assert str(e) == "undefined variable: zz"
    print("ok")
