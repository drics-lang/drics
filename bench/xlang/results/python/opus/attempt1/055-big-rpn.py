import re

_NUMBER = re.compile(r"-?[0-9]+")

# Python limits int<->str conversions of huge numbers (4300 digits by default,
# never configurable below 640), so convert in chunks under that limit.
_CHUNK = 500


def _parse_int(text: str) -> int:
    negative = text.startswith("-")
    digits = text[1:] if negative else text

    # Little-endian list of base 10**_CHUNK limbs.
    parts = [
        int(digits[max(0, end - _CHUNK):end])
        for end in range(len(digits), 0, -_CHUNK)
    ]
    if len(parts) > 1:
        base = 10 ** _CHUNK
        while len(parts) > 1:
            merged = []
            for i in range(0, len(parts), 2):
                if i + 1 < len(parts):
                    merged.append(parts[i] + parts[i + 1] * base)
                else:
                    merged.append(parts[i])
            parts = merged
            if len(parts) > 1:
                base *= base

    value = parts[0]
    return -value if negative else value


def _format_int(value: int) -> str:
    sign = "-" if value < 0 else ""
    n = abs(value)

    # powers[i] == 10 ** (_CHUNK * 2**i); the last one exceeds n.
    powers = [10 ** _CHUNK]
    while powers[-1] <= n:
        powers.append(powers[-1] * powers[-1])

    out = []

    def emit(x: int, level: int) -> None:
        # Requires x < powers[level]; emits exactly _CHUNK * 2**level digits.
        if level == 0:
            out.append(str(x).zfill(_CHUNK))
            return
        high, low = divmod(x, powers[level - 1])
        emit(high, level - 1)
        emit(low, level - 1)

    emit(n, len(powers) - 1)
    digits = "".join(out).lstrip("0")
    return sign + digits if digits else "0"


def rpn_big(src: str) -> str:
    stack = []
    for pos, token in enumerate(src.split(), 1):
        if token in ("+", "-", "*"):
            if len(stack) < 2:
                raise ValueError(f"token {pos}: stack underflow")
            b = stack.pop()
            a = stack.pop()
            if token == "+":
                stack.append(a + b)
            elif token == "-":
                stack.append(a - b)
            else:
                stack.append(a * b)
        elif _NUMBER.fullmatch(token):
            stack.append(_parse_int(token))
        else:
            raise ValueError(f"token {pos}: bad token: {token}")

    if not stack:
        raise ValueError("empty expression")
    if len(stack) > 1:
        raise ValueError(f"leftover values: {len(stack)}")
    return _format_int(stack[0])


if __name__ == "__main__":
    def _error(src: str) -> str:
        try:
            rpn_big(src)
        except ValueError as exc:
            return str(exc)
        raise AssertionError("expected ValueError")

    assert rpn_big(
        "12345678901234567890 98765432109876543210 *"
    ) == "1219326311370217952237463801111263526900"
    assert rpn_big("3 10 -") == "-7"
    assert rpn_big("-0") == "0"
    assert rpn_big("007") == "7"
    assert rpn_big("-5 5 +") == "0"
    assert _error("1 2 + *") == "token 4: stack underflow"
    assert _error("1 +5") == "token 2: bad token: +5"
    assert _error("1 \u0662") == "token 2: bad token: \u0662"
    assert _error("  ") == "empty expression"
    assert _error("1 2 3") == "leftover values: 3"
    big = "-" + "1234567890" * 2000
    assert rpn_big(big) == big
    assert rpn_big("1" + "0" * 9000 + " 1 -") == "9" * 9000
    print("ok")
