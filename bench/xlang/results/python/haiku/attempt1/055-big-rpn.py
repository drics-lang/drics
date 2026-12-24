import sys  # noqa: F401  (standard library only; no I/O or global state changes)

_LEAF = 1000  # max digits converted per chunk (keeps int<->str well under the digit limit)
_OPS = ("+", "-", "*")


def _parse_number(tok: str) -> int:
    """Convert a validated token (optional '-' then ASCII digits) to an int."""
    neg = tok[0] == "-"
    digits = tok[1:] if neg else tok
    val = 0
    for i in range(0, len(digits), _LEAF):
        chunk = digits[i:i + _LEAF]
        val = val * (10 ** len(chunk)) + int(chunk)
    return -val if neg else val


def _is_number(tok: str) -> bool:
    body = tok[1:] if tok.startswith("-") else tok
    if not body:
        return False
    return all("0" <= c <= "9" for c in body)


def _dec_pad(n: int, width: int) -> str:
    """Return exactly `width` decimal digits of n (zero padded), requires 0 <= n < 10**width."""
    if width <= _LEAF:
        return str(n).zfill(width)
    # largest block size w = _LEAF * 2**i with w < width
    w = _LEAF
    while (w << 1) < width:
        w <<= 1
    hi, lo = divmod(n, 10 ** w)
    return _dec_pad(hi, width - w) + _dec_pad(lo, w)


def _format_number(n: int) -> str:
    if n == 0:
        return "0"
    neg = n < 0
    m = -n if neg else n
    # digit count upper bound: 10**width > 2**bits > m
    width = m.bit_length() * 30103 // 100000 + 2
    s = _dec_pad(m, width).lstrip("0")
    if not s:
        s = "0"
    return "-" + s if neg else s


def rpn_big(src: str) -> str:  # raises ValueError on error
    stack = []
    for idx, tok in enumerate(src.split(), start=1):
        if tok in _OPS:
            if len(stack) < 2:
                raise ValueError(f"token {idx}: stack underflow")
            b = stack.pop()
            a = stack.pop()
            if tok == "+":
                stack.append(a + b)
            elif tok == "-":
                stack.append(a - b)
            else:
                stack.append(a * b)
        elif _is_number(tok):
            stack.append(_parse_number(tok))
        else:
            raise ValueError(f"token {idx}: bad token: {tok}")

    if not stack:
        raise ValueError("empty expression")
    if len(stack) > 1:
        raise ValueError(f"leftover values: {len(stack)}")
    return _format_number(stack[0])


if __name__ == "__main__":
    assert rpn_big("12345678901234567890 98765432109876543210 *") == "1219326311370217952237463801111263526900"
    assert rpn_big("3 10 -") == "-7"
    assert rpn_big("007 -0 +") == "7"
    assert rpn_big("-0") == "0"
    assert rpn_big("2 3 4 * +") == "14"
    try:
        rpn_big("1 2 + *")
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "token 4: stack underflow", str(e)
    try:
        rpn_big("1 x +")
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "token 2: bad token: x", str(e)
    try:
        rpn_big("   ")
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "empty expression", str(e)
    try:
        rpn_big("1 2")
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "leftover values: 2", str(e)
    big = "9" * 200
    assert rpn_big(f"{big} {big} *") == str(int(big) * int(big))
    huge = " ".join(["9" * 200] * 3000) + " " + " ".join(["*"] * 2999)
    assert rpn_big(huge) == str(int("9" * 200) ** 3000)
    print("all tests passed")
