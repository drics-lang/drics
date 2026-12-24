"""Parse and evaluate integer arithmetic expressions with exact errors."""

_DIGITS = "0123456789"
_ALLOWED = frozenset(_DIGITS + " +-*/%()")
_PRECEDENCE = {"+": 1, "-": 1, "*": 2, "/": 2, "%": 2, "neg": 3}


def _check_characters(src: str) -> None:
    for pos, char in enumerate(src):
        if char not in _ALLOWED:
            raise ValueError(f"unexpected character '{char}' at {pos}")


def _tokenize(src: str):
    """Yield (token, position); numbers are ints, other tokens are strings."""
    pos = 0
    length = len(src)
    while pos < length:
        char = src[pos]
        if char in _DIGITS:
            end = pos + 1
            while end < length and src[end] in _DIGITS:
                end += 1
            # Leading zeros are stripped to avoid int()'s digit-count limit.
            yield int(src[pos:end].lstrip("0") or "0"), pos
            pos = end
            continue
        if char != " ":
            yield char, pos
        pos += 1


def _parse(src: str) -> list:
    """Return the expression in postfix order, or raise on a syntax error."""
    output = []
    operators = []
    depth = 0
    need_operand = True

    for token, pos in _tokenize(src):
        if need_operand:
            if isinstance(token, int):
                output.append(token)
                need_operand = False
            elif token == "-":
                operators.append("neg")
            elif token == "(":
                operators.append("(")
                depth += 1
            else:
                raise ValueError(f"expected a number at {pos}")
        elif token in ("+", "-", "*", "/", "%"):
            precedence = _PRECEDENCE[token]
            while (operators and operators[-1] != "("
                   and _PRECEDENCE[operators[-1]] >= precedence):
                output.append(operators.pop())
            operators.append(token)
            need_operand = True
        elif token == ")" and depth:
            while operators[-1] != "(":
                output.append(operators.pop())
            operators.pop()
            depth -= 1
        elif depth:
            raise ValueError(f"expected ')' at {pos}")
        else:
            raise ValueError(f"unexpected token at {pos}")

    if need_operand or depth:
        raise ValueError("unexpected end of input")

    output.extend(reversed(operators))
    return output


def _evaluate(postfix: list) -> int:
    values = []
    for item in postfix:
        if isinstance(item, int):
            values.append(item)
            continue
        if item == "neg":
            values[-1] = -values[-1]
            continue

        right = values.pop()
        left = values[-1]
        if item == "+":
            values[-1] = left + right
        elif item == "-":
            values[-1] = left - right
        elif item == "*":
            values[-1] = left * right
        else:
            if right == 0:
                raise ValueError("division by zero")
            quotient = abs(left) // abs(right)
            if (left < 0) != (right < 0):
                quotient = -quotient
            values[-1] = quotient if item == "/" else left - right * quotient
    return values[0]


def eval_arith(src: str) -> int:
    _check_characters(src)
    return _evaluate(_parse(src))
