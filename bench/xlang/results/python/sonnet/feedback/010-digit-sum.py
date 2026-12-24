def digit_sum(n: int) -> int:
    """Return the sum of the decimal digits of the absolute value of n."""
    remaining = abs(n)
    result = 0
    while remaining:
        remaining, digit = divmod(remaining, 10)
        result += digit
    assert result >= 0
    return result


if __name__ == "__main__":
    assert digit_sum(0) == 0
    assert digit_sum(123) == 6
    assert digit_sum(-45) == 9
