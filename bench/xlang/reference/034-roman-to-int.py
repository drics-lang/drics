def roman_to_int(s: str) -> int:
    if s == "":
        raise ValueError("empty numeral")
    v = {"I": 1, "V": 5, "X": 10, "L": 50, "C": 100, "D": 500, "M": 1000}
    for c in s:
        if c not in v:
            raise ValueError("invalid character: " + c)
    total = 0
    for i, c in enumerate(s):
        if i + 1 < len(s) and v[c] < v[s[i + 1]]:
            total -= v[c]
        else:
            total += v[c]
    return total
