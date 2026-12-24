import re

_INT_RE = re.compile(r"[+-]?[0-9]+")
_CHUNK = 4000  # stays below Python's int/str conversion digit limit


def _parse_int(token: str) -> int:
    """Convert a validated integer token, whatever its length."""
    digits = token.lstrip("+-")
    value = 0
    for i in range(0, len(digits), _CHUNK):
        part = digits[i:i + _CHUNK]
        value = value * 10 ** len(part) + int(part)
    return -value if token[0] == "-" else value


def _trunc_div(a: int, b: int) -> int:
    """Integer division truncating toward zero (exact for big integers)."""
    q = abs(a) // abs(b)
    return -q if (a < 0) != (b < 0) else q


def eval_rpn(expr: str) -> int:
    # Only the space character separates tokens.
    tokens = [t for t in expr.split(" ") if t]
    if not tokens:
        raise ValueError("empty expression")

    stack = []
    for token in tokens:
        if token in ("+", "-", "*", "/"):
            if len(stack) < 2:
                raise ValueError("stack underflow")
            b = stack.pop()
            a = stack.pop()
            if token == "+":
                stack.append(a + b)
            elif token == "-":
                stack.append(a - b)
            elif token == "*":
                stack.append(a * b)
            else:
                if b == 0:
                    raise ValueError("division by zero")
                stack.append(_trunc_div(a, b))
        elif _INT_RE.fullmatch(token):
            stack.append(_parse_int(token))
        else:
            raise ValueError(f"invalid token: {token}")

    if len(stack) != 1:
        raise ValueError("leftover values")
    return stack[0]


if __name__ == "__main__":
    def _error(expr: str) -> str:
        try:
            eval_rpn(expr)
        except ValueError as exc:
            return str(exc)
        raise AssertionError(f"no error for {expr!r}")

    assert eval_rpn("3 4 +") == 7
    assert eval_rpn("5 1 2 + 4 * + 3 -") == 14
    assert eval_rpn("7 2 /") == 3
    assert eval_rpn("-7 2 /") == -3
    assert eval_rpn("7 -2 /") == -3
    assert eval_rpn("-7 -2 /") == 3
    assert eval_rpn("  +5   -7  - ") == 12
    assert _error("") == "empty expression"
    assert _error("   ") == "empty expression"
    assert _error("1 +") == "stack underflow"
    assert _error("0 /") == "stack underflow"
    assert _error("1 0 /") == "division by zero"
    assert _error("1 x +") == "invalid token: x"
    assert _error("1 2\t+") == "invalid token: 2\t+"
    assert _error("1 2") == "leftover values"
    print("all tests passed")
