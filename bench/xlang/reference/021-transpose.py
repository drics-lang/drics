def transpose(m: list[list[int]]) -> list[list[int]]:
    if not m or not m[0]:
        return []
    return [[row[i] for row in m] for i in range(len(m[0]))]
