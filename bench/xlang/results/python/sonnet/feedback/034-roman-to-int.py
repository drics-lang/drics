def roman_to_int(s: str) -> int:
    """Convert a Roman numeral to an int; raises ValueError on error."""
    values = {"I": 1, "V": 5, "X": 10, "L": 50, "C": 100, "D": 500, "M": 1000}

    if not s:
        raise ValueError("empty numeral")
    for char in s:
        if char not in values:
            raise ValueError(f"invalid character: {char}")

    total = 0
    for i, char in enumerate(s):
        value = values[char]
        if i + 1 < len(s) and value < values[s[i + 1]]:
            total -= value
        else:
            total += value
    return total
