_NUMERALS = (
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
)


def to_roman(n: int) -> str:
    """Convert n (1..3999) to upper-case Roman numerals.

    Raises ValueError("out of range") if n is outside that range.
    """
    if n < 1 or n > 3999:
        raise ValueError("out of range")
    parts = []
    for value, symbol in _NUMERALS:
        count, n = divmod(n, value)
        parts.append(symbol * count)
    return "".join(parts)


if __name__ == "__main__":
    assert to_roman(1) == "I"
    assert to_roman(4) == "IV"
    assert to_roman(9) == "IX"
    assert to_roman(40) == "XL"
    assert to_roman(90) == "XC"
    assert to_roman(400) == "CD"
    assert to_roman(1994) == "MCMXCIV"
    assert to_roman(3888) == "MMMDCCCLXXXVIII"
    assert to_roman(3999) == "MMMCMXCIX"
    for bad in (0, -1, 4000):
        try:
            to_roman(bad)
        except ValueError as e:
            assert str(e) == "out of range"
        else:
            raise AssertionError(f"expected ValueError for {bad}")
    print("all tests passed")
