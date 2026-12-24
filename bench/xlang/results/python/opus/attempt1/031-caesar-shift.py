def caesar_shift(text: str, shift: int) -> str:
    """Shift ASCII letters in text forward by shift places, preserving case."""
    lower = "abcdefghijklmnopqrstuvwxyz"
    upper = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    k = shift % 26
    table = str.maketrans(
        lower + upper,
        lower[k:] + lower[:k] + upper[k:] + upper[:k],
    )
    return text.translate(table)


if __name__ == "__main__":
    assert caesar_shift("abc", 1) == "bcd"
    assert caesar_shift("Hello, World!", 3) == "Khoor, Zruog!"
    assert caesar_shift("xyz", 3) == "abc"
    assert caesar_shift("abc", -1) == "zab"
    assert caesar_shift("abc", 27) == "bcd"
    assert caesar_shift("abc", -27) == "zab"
    assert caesar_shift("XYZ", 3) == "ABC"
    assert caesar_shift("Café 123", 1) == "Dbgé 123"
    assert caesar_shift("", 5) == ""
    assert caesar_shift("Same", 0) == "Same"
    assert caesar_shift("Same", 26) == "Same"
    print("All tests passed.")
