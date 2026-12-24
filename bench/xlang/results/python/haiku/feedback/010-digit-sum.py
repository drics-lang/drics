def digit_sum(n: int) -> int:
    m = abs(n)
    result = 0
    while m > 0:
        m, d = divmod(m, 10)
        result += d
    assert result >= 0, "postcondition violated: digit sum must be non-negative"
    return result


if __name__ == "__main__":
    assert digit_sum(0) == 0
    assert digit_sum(123) == 6
    assert digit_sum(-45) == 9
    assert digit_sum(9) == 9
    assert digit_sum(-1) == 1
    assert digit_sum(10**50) == 1
    assert digit_sum(-(10**50 - 1)) == 450
    assert digit_sum(1000000007) == 8
    print("all tests passed")
