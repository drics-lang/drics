import re

_NUMBER = re.compile(r"-?[0-9]+")

# Kept below 640, the smallest limit Python allows for int <-> str conversion,
# so conversions work under any setting without changing global state.
_CHUNK = 600


def _parse_digits(digits: str) -> int:
    """Convert a string of ASCII digits of any length to an int."""
    if len(digits) <= _CHUNK:
        return int(digits)
    half = len(digits) // 2
    high = _parse_digits(digits[:-half])
    low = _parse_digits(digits[-half:])
    return high * 10 ** half + low


def _format_natural(n: int) -> str:
    """Convert a non-negative int of any size to decimal text."""
    # A number with at most 3 * _CHUNK bits has fewer than _CHUNK digits.
    if n.bit_length() <= 3 * _CHUNK:
        return str(n)
    # log10(2) is about 0.30103, so this splits off about half of the digits.
    half = n.bit_length() * 30103 // 200000
    high, low = divmod(n, 10 ** half)
    return _format_natural(high) + _format_natural(low).zfill(half)


def rpn_big(src: str) -> str:
    """Evaluate a reverse Polish notation expression with big integers."""
    stack = []
    for index, token in enumerate(src.split(), 1):
        if token in ("+", "-", "*"):
            if len(stack) < 2:
                raise ValueError(f"token {index}: stack underflow")
            b = stack.pop()
            a = stack.pop()
            if token == "+":
                stack.append(a + b)
            elif token == "-":
                stack.append(a - b)
            else:
                stack.append(a * b)
        elif _NUMBER.fullmatch(token):
            if token[0] == "-":
                stack.append(-_parse_digits(token[1:]))
            else:
                stack.append(_parse_digits(token))
        else:
            raise ValueError(f"token {index}: bad token: {token}")

    if not stack:
        raise ValueError("empty expression")
    if len(stack) > 1:
        raise ValueError(f"leftover values: {len(stack)}")

    result = stack[0]
    sign = "-" if result < 0 else ""
    return sign + _format_natural(abs(result))
