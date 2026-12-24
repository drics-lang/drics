from helpers import parse_ini, read_text


def load_settings(path: str) -> dict[str, str]:
    return parse_ini(read_text(path))
