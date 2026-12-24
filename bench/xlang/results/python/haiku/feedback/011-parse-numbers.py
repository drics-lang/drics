import re

_INT_PATTERN = re.compile(r"[+-]?[0-9]+")
_INT64_MIN = -(1 << 63)
_INT64_MAX = (1 << 63) - 1
_MAX_DIGITS = 19  # more significant digits than this cannot fit in int64


def _parse_item(item: str) -> int:
    """Parse one already-trimmed item as a 64-bit signed integer."""
    if not _INT_PATTERN.fullmatch(item):
        raise ValueError("invalid number: " + item)

    body = item[1:] if item[0] in "+-" else item
    if len(body.lstrip("0")) > _MAX_DIGITS:
        raise ValueError("invalid number: " + item)

    value = int(item)
    if not (_INT64_MIN <= value <= _INT64_MAX):
        raise ValueError("invalid number: " + item)
    return value


def parse_numbers(text: str) -> list[int]:  # raises ValueError on error
    if text.strip(" ") == "":
        return []

    result: list[int] = []
    for raw_item in text.split(","):
        result.append(_parse_item(raw_item.strip(" ")))
    return result


if __name__ == "__main__":
    assert parse_numbers("1,2,3") == [1, 2, 3]
    assert parse_numbers(" 4 , -5 ,6 ") == [4, -5, 6]
    assert parse_numbers("") == []
    assert parse_numbers("   ") == []
    assert parse_numbers("+7") == [7]
    assert parse_numbers("9223372036854775807") == [9223372036854775807]
    assert parse_numbers("-9223372036854775808") == [-9223372036854775808]

    for bad, msg in [
        ("1,,2", "invalid number: "),
        ("1,", "invalid number: "),
        ("1,abc,3", "invalid number: abc"),
        ("9223372036854775808", "invalid number: 9223372036854775808"),
        ("-9223372036854775809", "invalid number: -9223372036854775809"),
        ("+", "invalid number: +"),
        ("1.5", "invalid number: 1.5"),
        ("1_000", "invalid number: 1_000"),
        ("\u0661", "invalid number: \u0661"),
    ]:
        try:
            parse_numbers(bad)
        except ValueError as exc:
            assert str(exc) == msg, (bad, str(exc))
        else:
            raise AssertionError("expected ValueError for " + repr(bad))

    print("all tests passed")
