def luhn_valid(s: str) -> bool:
    digits = []
    for c in s:
        if c == " ":
            continue
        if not ("0" <= c <= "9"):
            return False
        digits.append(ord(c) - 48)
    if len(digits) < 2:
        return False
    total = 0
    for k, d in enumerate(reversed(digits)):
        if k % 2 == 1:
            d *= 2
            if d > 9:
                d -= 9
        total += d
    return total % 10 == 0
