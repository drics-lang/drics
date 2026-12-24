_INT64_MIN = -(2 ** 63)
_INT64_MAX = 2 ** 63 - 1
_DIGITS = frozenset("0123456789")


def _parse_int64(item: str) -> int:
    """Parse one trimmed item, raising ValueError if it is not a 64-bit integer."""
    message = "invalid number: " + item
    negative = item.startswith("-")
    digits = item[1:] if item[:1] in ("+", "-") else item
    if not digits or not all(ch in _DIGITS for ch in digits):
        raise ValueError(message)

    # Drop leading zeros, then reject overlong values before calling int(),
    # which has its own limit on the length of its input.
    significant = digits.lstrip("0") or "0"
    if len(significant) > 19:
        raise ValueError(message)

    value = int(significant)
    if negative:
        value = -value
    if not _INT64_MIN <= value <= _INT64_MAX:
        raise ValueError(message)
    return value


def parse_numbers(text: str) -> list[int]:
    """Parse comma-separated 64-bit signed integers, ignoring surrounding spaces."""
    if not text.strip(" "):
        return []
    return [_parse_int64(item.strip(" ")) for item in text.split(",")]


if __name__ == "__main__":
    def _error(text: str) -> str:
        try:
            parse_numbers(text)
        except ValueError as exc:
            return str(exc)
        raise AssertionError("expected ValueError for " + repr(text))

    assert parse_numbers("1,2,3") == [1, 2, 3]
    assert parse_numbers(" 4 , -5 ,6 ") == [4, -5, 6]
    assert parse_numbers("") == []
    assert parse_numbers("   ") == []
    assert parse_numbers("+7,-0,007") == [7, 0, 7]
    assert parse_numbers("9223372036854775807,-9223372036854775808") == [
        9223372036854775807,
        -9223372036854775808,
    ]
    assert parse_numbers("0" * 5000 + "1") == [1]
    assert _error("1,,2") == "invalid number: "
    assert _error("1,2,") == "invalid number: "
    assert _error(",") == "invalid number: "
    assert _error("1, abc ,x") == "invalid number: abc"
    assert _error("1_000") == "invalid number: 1_000"
    assert _error("+-1") == "invalid number: +-1"
    assert _error("- 1") == "invalid number: - 1"
    assert _error("-") == "invalid number: -"
    assert _error("\u0661") == "invalid number: \u0661"
    assert _error("9223372036854775808") == "invalid number: 9223372036854775808"
    assert _error("-9223372036854775809") == "invalid number: -9223372036854775809"
    assert _error("9" * 5000) == "invalid number: " + "9" * 5000
    print("all tests passed")
