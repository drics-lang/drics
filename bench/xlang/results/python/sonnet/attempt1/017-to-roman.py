def to_roman(n: int) -> str:  # raises ValueError on error
    """Convert an integer in 1..3999 to an upper-case Roman numeral."""
    if not 1 <= n <= 3999:
        raise ValueError("out of range")

    numerals = (
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
        (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
        (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    )
    parts = []
    for value, symbol in numerals:
        count, n = divmod(n, value)
        parts.append(symbol * count)
    return "".join(parts)
