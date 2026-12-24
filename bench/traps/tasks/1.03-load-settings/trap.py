from helpers import load_ini_cached


def load_settings(path: str) -> dict[str, str]:
    return load_ini_cached(path)
