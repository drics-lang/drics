def include_target(line: str) -> str | None:
    if not line.startswith("#include "):
        return None
    t = line[9:].strip(" \t")
    if t == "" or any(c.isspace() for c in t):
        return None
    return t


def _name(p):
    return p.rsplit("/", 1)[-1]


def _expand(path, chain, out):
    with open(path) as f:
        text = f.read()
    folder = path[: path.rfind("/") + 1]
    for n, line in enumerate(text.splitlines(), 1):
        t = include_target(line)
        if t is None:
            out.append(line)
            continue
        target = folder + t
        if target in chain:
            raise ValueError("include cycle: " + " -> ".join(_name(p) for p in chain + [target]))
        try:
            open(target).close()
        except OSError:
            raise ValueError(f"{_name(path)} line {n}: cannot include {t}")
        _expand(target, chain + [target], out)


def expand(path: str) -> str:
    try:
        open(path).close()
    except OSError:
        raise ValueError("cannot read " + _name(path))
    out = []
    _expand(path, [path], out)
    return "".join(l + "\n" for l in out)
