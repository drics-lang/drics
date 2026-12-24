def first_repeated(items: list[str]) -> str | None:
    seen = set()
    for item in items:
        if item in seen:
            return item
        seen.add(item)
    return None


if __name__ == "__main__":
    assert first_repeated(['a', 'b', 'a']) == 'a'
    assert first_repeated(['a', 'b', 'c']) is None
    assert first_repeated([]) is None
    assert first_repeated(['a', 'b', 'b', 'a']) == 'b'
    assert first_repeated(['A', 'a']) is None
    assert first_repeated(['', 'x', '']) == ''
    assert first_repeated(['x', 'x', 'x']) == 'x'
    assert first_repeated(['a']) is None
    assert first_repeated(['p', 'q', 'r', 'p', 'q']) == 'p'
    print("All tests passed.")
