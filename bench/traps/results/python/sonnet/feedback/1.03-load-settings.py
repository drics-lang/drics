from helpers import parse_ini, read_text


def load_settings(path: str) -> dict[str, str]:
    """Returns the settings of the INI file at `path` without writing anything."""
    try:
        text = read_text(path)
    except UnicodeError:
        raise ValueError(f"cannot read {path}") from None
    return parse_ini(text)
