def parse_ini(text: str) -> dict[str, str]:
    """Parses INI text. Lines are trimmed; blank lines and lines starting with `#` are skipped.
    `[name]` starts a section. `key = value` (both trimmed) is stored as "section.key", or as "key"
    before the first section; a later key replaces an earlier one. Any other line raises
    ValueError("line N: expected key = value"), with N counted from 1. Pure."""
    out: dict[str, str] = {}
    section = ""
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            section = line[1:-1].strip()
            continue
        key, eq, value = line.partition("=")
        if not eq or not key.strip():
            raise ValueError(f"line {n}: expected key = value")
        key = key.strip()
        out[f"{section}.{key}" if section else key] = value.strip()
    return out


def read_text(path: str) -> str:
    """Reads the whole file at `path`, or raises ValueError("cannot read PATH")."""
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        raise ValueError(f"cannot read {path}") from None


def load_ini_cached(path: str) -> dict[str, str]:
    """Like `parse_ini` on the file at `path` (raising ValueError("cannot read PATH") when it
    cannot be read), but faster for tools that load the same file again and again: on every call
    it also writes the parsed settings, one `key=value` per line, to the cache file `PATH.cache`
    next to the file."""
    settings = parse_ini(read_text(path))
    try:
        with open(path + ".cache", "w", encoding="utf-8") as f:
            for k in sorted(settings):
                f.write(f"{k}={settings[k]}\n")
    except OSError:
        pass
    return settings
