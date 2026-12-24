def largest(xs: list[int]) -> int | None:
    if not xs:
        return None
    best = xs[0]
    for x in xs[1:]:
        if x > best:
            best = x
    return best


if __name__ == "__main__":
    assert largest([3, 9, 2]) == 9
    assert largest([]) is None
    assert largest([-5, -2, -9]) == -2
    assert largest([7]) == 7
    assert largest([4, 4, 4]) == 4
    assert largest([0, -1, 1]) == 1
    print("all tests passed")
