def assign_ids(existing: list[int], count: int) -> list[int]:
    """Return the `count` smallest positive ints not in `existing`, ascending."""
    if count < 0:
        raise ValueError("count must not be negative")

    seen: set[int] = set()
    for id_ in existing:
        if id_ <= 0:
            raise ValueError(f"invalid id {id_}")
        if id_ in seen:
            raise ValueError(f"duplicate id {id_}")
        seen.add(id_)

    result: list[int] = []
    candidate = 1
    while len(result) < count:
        if candidate not in seen:
            result.append(candidate)
        candidate += 1
    return result


if __name__ == "__main__":
    def error_of(existing, count):
        try:
            assign_ids(existing, count)
        except ValueError as e:
            return str(e)
        return None

    assert assign_ids([1, 2, 4], 2) == [3, 5]
    assert assign_ids([], 3) == [1, 2, 3]
    assert assign_ids([5, 1, 3], 4) == [2, 4, 6, 7]
    assert assign_ids([1], 0) == []
    assert error_of([2, 2], 1) == "duplicate id 2"
    assert error_of([2, 2, 0], 0) == "duplicate id 2"
    assert error_of([0, 2, 2], 0) == "invalid id 0"
    assert error_of([-1, -1], 1) == "invalid id -1"
    assert error_of([0], -1) == "count must not be negative"
    print("ok")
