VALUES = {
    "I": 1,
    "V": 5,
    "X": 10,
    "L": 50,
    "C": 100,
    "D": 500,
    "M": 1000,
}


def roman_to_int(s: str) -> int:  # raises ValueError on error
    if s == "":
        raise ValueError("empty numeral")

    for ch in s:
        if ch not in VALUES:
            raise ValueError(f"invalid character: {ch}")

    total = 0
    n = len(s)
    for i, ch in enumerate(s):
        value = VALUES[ch]
        if i + 1 < n and value < VALUES[s[i + 1]]:
            total -= value
        else:
            total += value
    return total


if __name__ == "__main__":
    assert roman_to_int("III") == 3
    assert roman_to_int("IV") == 4
    assert roman_to_int("MCMXCIV") == 1994
    assert roman_to_int("IIII") == 4
    assert roman_to_int("IM") == 999

    for bad, msg in [("", "empty numeral"), ("abc", "invalid character: a"),
                     ("MX V", "invalid character:  "), ("XIIZ", "invalid character: Z")]:
        try:
            roman_to_int(bad)
        except ValueError as e:
            assert str(e) == msg, (bad, str(e))
        else:
            raise AssertionError(f"no error for {bad!r}")

    print("all tests passed")
