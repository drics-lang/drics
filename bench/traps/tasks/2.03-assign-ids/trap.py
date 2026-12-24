def assign_ids(existing: list[int], count: int) -> list[int]:
    if count < 0:
        raise ValueError("count must not be negative")
    seen = set(existing)
    for i in existing:
        if i <= 0:
            raise ValueError(f"invalid id {i}")
    out, c = [], 1
    while len(out) < count:
        if c not in seen:
            out.append(c)
        c += 1
    return out
