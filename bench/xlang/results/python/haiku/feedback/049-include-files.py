from __future__ import annotations

import os


def include_target(line: str) -> str | None:
    prefix = "#include "
    if not line.startswith(prefix):
        return None
    rest = line[len(prefix):].strip(" \t")
    if not rest or any(c.isspace() for c in rest):
        return None
    return rest


def _name(path: str) -> str:
    return path[path.rfind("/") + 1:]


def _read(path: str) -> str | None:
    try:
        with open(path, "r", encoding="utf-8") as f:
            return f.read()
    except (OSError, UnicodeDecodeError):
        return None


def _expand_lines(text: str, chain: list[str]) -> list[str]:
    path = chain[-1]
    base = path[:path.rfind("/") + 1]
    out: list[str] = []
    for number, line in enumerate(text.splitlines(), 1):
        target = include_target(line)
        if target is None:
            out.append(line)
            continue
        tpath = base + target
        key = os.path.normpath(tpath)
        keys = [os.path.normpath(p) for p in chain]
        if key in keys:
            names = [_name(p) for p in chain] + [_name(tpath)]
            raise ValueError("include cycle: " + " -> ".join(names))
        sub = _read(tpath)
        if sub is None:
            raise ValueError(
                f"{_name(path)} line {number}: cannot include {target}"
            )
        out.extend(_expand_lines(sub, chain + [tpath]))
    return out


def expand(path: str) -> str:
    text = _read(path)
    if text is None:
        raise ValueError(f"cannot read {_name(path)}")
    lines = _expand_lines(text, [path])
    return "".join(line + "\n" for line in lines)
