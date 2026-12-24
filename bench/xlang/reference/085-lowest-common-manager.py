def _chain(managers: dict[str, str], name: str) -> list[str] | None:
    if name not in managers and name not in managers.values():
        return None
    chain = [name]
    cur = name
    while cur in managers:
        cur = managers[cur]
        if cur in chain:
            return None
        chain.append(cur)
    return chain


def lowest_common(managers: dict[str, str], a: str, b: str) -> str | None:
    ca = _chain(managers, a)
    cb = _chain(managers, b)
    if ca is None or cb is None:
        return None
    for p in ca:
        if p in cb:
            return p
    return None
