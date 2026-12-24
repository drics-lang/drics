_VALUES = {
    "I": 1,
    "V": 5,
    "X": 10,
    "L": 50,
    "C": 100,
    "D": 500,
    "M": 1000,
}


def roman_to_int(s: str) -> int:
    """Convert a Roman numeral to an int; raises ValueError on error."""
    if not s:
        raise ValueError("empty numeral")

    values = []
    for ch in s:
        if ch not in _VALUES:
            raise ValueError(f"invalid character: {ch}")
        values.append(_VALUES[ch])

    total = values[-1]
    for current, following in zip(values, values[1:]):
        if current < following:
            total -= current
        else:
            total += current
    return total


if __name__ == "__main__":
    assert roman_to_int("III") == 3
    assert roman_to_int("IV") == 4
    assert roman_to_int("IIII") == 4
    assert roman_to_int("IM") == 999
    assert roman_to_int("MCMXCIV") == 1994
    # Only the immediately following symbol matters: 1 is added, 1 subtracted.
    assert roman_to_int("IIX") == 10

    for text, message in [
        ("", "empty numeral"),
        ("xiv", "invalid character: x"),
        ("X V", "invalid character:  "),
        ("XAB", "invalid character: A"),
    ]:
        try:
            roman_to_int(text)
        except ValueError as exc:
            assert str(exc) == message
        else:
            raise AssertionError(f"no error for {text!r}")

    print("all tests passed")
