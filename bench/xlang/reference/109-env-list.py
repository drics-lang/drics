import os


def env_list(name: str, fallback: list[str]) -> list[str]:
    value = os.environ.get(name)
    if value is None:
        return fallback
    out = []
    for part in value.split(","):
        item = part.strip(" ")
        if item != "":
            out.append(item)
    return out
