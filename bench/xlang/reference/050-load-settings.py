import os
import re
from typing import Callable

NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def expand_vars(text: str, lookup: Callable[[str], str | None]) -> str:
    out, i = [], 0
    while i < len(text):
        if text.startswith("$$", i):
            out.append("$"); i += 2
        elif text.startswith("${", i):
            j = text.find("}", i + 2)
            if j < 0:
                raise ValueError(f"unclosed ${{ at {i}")
            name = text[i + 2:j]
            if not NAME.fullmatch(name):
                raise ValueError(f'bad variable name: "{name}"')
            v = lookup(name)
            if v is None:
                raise ValueError("undefined variable: " + name)
            out.append(v); i = j + 1
        else:
            out.append(text[i]); i += 1
    return "".join(out)


def load_settings(path: str) -> dict[str, str]:
    try:
        with open(path) as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read " + path)
    settings = {}
    for n, line in enumerate(text.splitlines(), 1):
        s = line.strip()
        if s == "" or s.startswith("#"):
            continue
        if "=" not in s:
            raise ValueError(f"line {n}: missing =")
        k, _, v = s.partition("=")
        k, v = k.strip(), v.strip()
        if not NAME.fullmatch(k):
            raise ValueError(f'line {n}: bad key: "{k}"')
        try:
            settings[k] = expand_vars(v, lambda nm: settings[nm] if nm in settings else os.environ.get(nm))
        except ValueError as e:
            raise ValueError(f"line {n}: {e}")
    return settings
