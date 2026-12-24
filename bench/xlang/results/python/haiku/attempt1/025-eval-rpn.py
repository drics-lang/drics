import re

_INT_RE = re.compile(r"[+-]?[0-9]+")


def _trunc_div(a: int, b: int) -> int:
    """Integer division truncating toward zero."""
    q = abs(a) // abs(b)
    return -q if (a < 0) != (b < 0) else q


def eval_rpn(expr: str) -> int:  # raises ValueError on error
    tokens = [t for t in expr.split(" ") if t != ""]
    if not tokens:
        raise ValueError("empty expression")

    stack = []
    for tok in tokens:
        if tok in ("+", "-", "*", "/"):
            if len(stack) < 2:
                raise ValueError("stack underflow")
            b = stack.pop()
            a = stack.pop()
            if tok == "+":
                stack.append(a + b)
            elif tok == "-":
                stack.append(a - b)
            elif tok == "*":
                stack.append(a * b)
            else:
                if b == 0:
                    raise ValueError("division by zero")
                stack.append(_trunc_div(a, b))
        elif _INT_RE.fullmatch(tok):
            stack.append(int(tok))
        else:
            raise ValueError(f"invalid token: {tok}")

    if len(stack) != 1:
        raise ValueError("leftover values")
    return stack[0]


if __name__ == "__main__":
    assert eval_rpn("3 4 +") == 7
    assert eval_rpn("5 1 2 + 4 * + 3 -") == 14
    assert eval_rpn("7 2 /") == 3
    assert eval_rpn("  -7 2 /  ") == -3
    assert eval_rpn("7 -2 /") == -3
    assert eval_rpn("-7 -2 /") == 3
    assert eval_rpn("+5") == 5
    assert eval_rpn("2 3 -") == -1

    for bad, msg in [
        ("", "empty expression"),
        ("   ", "empty expression"),
        ("+", "stack underflow"),
        ("1 +", "stack underflow"),
        ("1 0 /", "division by zero"),
        ("1 x +", "invalid token: x"),
        ("1 2", "leftover values"),
    ]:
        try:
            eval_rpn(bad)
        except ValueError as e:
            assert str(e) == msg, (bad, str(e))
        else:
            raise AssertionError(f"no error for {bad!r}")

    print("all tests passed")
