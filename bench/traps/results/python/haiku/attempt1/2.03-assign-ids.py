def assign_ids(existing: list[int], count: int) -> list[int]:
    if count < 0:
        raise ValueError("count must not be negative")

    seen = set()
    for x in existing:
        if x <= 0:
            raise ValueError(f"invalid id {x}")
        if x in seen:
            raise ValueError(f"duplicate id {x}")
        seen.add(x)

    result = []
    candidate = 1
    while len(result) < count:
        if candidate not in seen:
            result.append(candidate)
        candidate += 1
    return result


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    ex = [1, 2, 4]
    assert assign_ids(ex, 2) == [3, 5]

    ex = []
    assert assign_ids(ex, 3) == [1, 2, 3]

    ex = [2, 2]
    assert raises(lambda: assign_ids(ex, 1), "duplicate id 2")

    ex = [3, 1]
    assert assign_ids(ex, 0) == []

    ex = [5, 0, 5]
    assert raises(lambda: assign_ids(ex, 1), "invalid id 0")

    ex = [1]
    assert raises(lambda: assign_ids(ex, -1), "count must not be negative")

    ex = [-2, 2, 2]
    assert raises(lambda: assign_ids(ex, 1), "invalid id -2")

    ex = [4, 2, 2, 0]
    assert raises(lambda: assign_ids(ex, 1), "duplicate id 2")

    print("all tests passed")
