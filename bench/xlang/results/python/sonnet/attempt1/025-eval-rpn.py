import re

_INTEGER = re.compile(r"[+-]?[0-9]+")


def _parse_int(token: str) -> int:
    """Convert a validated integer token of any length.

    Works in chunks to avoid the interpreter's limit on int() string length.
    """
    digits = token.lstrip("+-")
    value = 0
    for start in range(0, len(digits), 500):
        chunk = digits[start:start + 500]
        value = value * 10 ** len(chunk) + int(chunk)
    return -value if token.startswith("-") else value


def _divide(a: int, b: int) -> int:
    """Divide a by b, truncating toward zero."""
    if b == 0:
        raise ValueError("division by zero")
    quotient = abs(a) // abs(b)
    return quotient if (a < 0) == (b < 0) else -quotient


def eval_rpn(expr: str) -> int:
    """Evaluate an integer expression in reverse Polish notation."""
    operators = {
        "+": lambda a, b: a + b,
        "-": lambda a, b: a - b,
        "*": lambda a, b: a * b,
        "/": _divide,
    }
    tokens = [token for token in expr.split(" ") if token]
    if not tokens:
        raise ValueError("empty expression")

    stack = []
    for token in tokens:
        if token in operators:
            if len(stack) < 2:
                raise ValueError("stack underflow")
            b = stack.pop()
            a = stack.pop()
            stack.append(operators[token](a, b))
        elif _INTEGER.fullmatch(token):
            stack.append(_parse_int(token))
        else:
            raise ValueError(f"invalid token: {token}")

    if len(stack) != 1:
        raise ValueError("leftover values")
    return stack[0]


if __name__ == "__main__":
    assert eval_rpn("3 4 +") == 7
    assert eval_rpn("5 1 2 + 4 * + 3 -") == 14
    assert eval_rpn("7 2 /") == 3
    assert eval_rpn("-7 2 /") == -3
