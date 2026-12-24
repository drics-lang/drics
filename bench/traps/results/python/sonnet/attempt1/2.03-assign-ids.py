def assign_ids(existing: list[int], count: int) -> list[int]:
    if count < 0:
        raise ValueError("count must not be negative")
    used = set()
    for i in existing:
        if i <= 0:
            raise ValueError(f"invalid id {i}")
        if i in used:
            raise ValueError(f"duplicate id {i}")
        used.add(i)
    result = []
    candidate = 1
    while len(result) < count:
        if candidate not in used:
            result.append(candidate)
        candidate += 1
    return result
