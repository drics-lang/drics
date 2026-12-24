def parse_ini(text: str) -> dict[str, dict[str, str]]:
    res: dict[str, dict[str, str]] = {}
    section = None
    for no, raw in enumerate(text.split("\n"), 1):
        line = raw.strip(" ")
        if line == "" or line[0] in ";#":
            continue
        if line[0] == "[":
            if not line.endswith("]") or len(line) < 2:
                raise ValueError(f"line {no}: bad section header")
            name = line[1:-1].strip(" ")
            if name == "":
                raise ValueError(f"line {no}: empty section name")
            section = name
            res.setdefault(name, {})
            continue
        if "=" not in line:
            raise ValueError(f"line {no}: expected key = value")
        key, _, val = line.partition("=")
        key, val = key.strip(" "), val.strip(" ")
        if key == "":
            raise ValueError(f"line {no}: empty key")
        if section is None:
            raise ValueError(f"line {no}: key outside section")
        if key in res[section]:
            raise ValueError(f"line {no}: duplicate key {key}")
        res[section][key] = val
    return res
