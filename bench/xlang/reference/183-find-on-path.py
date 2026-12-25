import os


def find_on_path(var_name: str, name: str) -> str:
    if name == "" or "/" in name:
        raise ValueError("bad name")
    value = os.environ.get(var_name)
    if value is None:
        raise ValueError(f"{var_name} is not set")
    for entry in value.split(":"):
        if entry == "":
            entry = "."
        cand = entry + name if entry.endswith("/") else entry + "/" + name
        try:
            with open(cand, encoding="utf-8") as f:
                f.read()
            return cand
        except (OSError, UnicodeDecodeError):
            continue
    raise ValueError(f"{name} not found")
