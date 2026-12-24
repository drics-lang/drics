"""Digit sum of an integer, with a checked postcondition."""

# Python limits int -> str conversion for very large integers (4300 digits by
# default, never configurable below 640), so digits are processed in chunks
# that always stay under that limit.
_CHUNK_DIGITS = 600
_CHUNK_BASE = 10 ** _CHUNK_DIGITS


def digit_sum(n: int) -> int:
    """Return the sum of the decimal digits of abs(n)."""
    remaining = abs(n)
    result = 0
    while remaining:
        remaining, chunk = divmod(remaining, _CHUNK_BASE)
        result += sum(int(digit) for digit in str(chunk))
    assert result >= 0, "postcondition violated: digit sum must be non-negative"
    return result


if __name__ == "__main__":
    assert digit_sum(0) == 0
    assert digit_sum(7) == 7
    assert digit_sum(123) == 6
    assert digit_sum(-45) == 9
    assert digit_sum(1000) == 1
    assert digit_sum(-999) == 27
    assert digit_sum(10 ** 600) == 1
    assert digit_sum(10 ** 5000 - 1) == 45000
    assert digit_sum(-(10 ** 5000)) == 1
    print("All tests passed.")
