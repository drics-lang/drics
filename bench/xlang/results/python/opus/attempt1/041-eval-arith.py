import re

_BAD_CHAR = re.compile(r"[^0-9 +\-*/%()]")
_TOKEN = re.compile(r"[0-9]+|[-+*/%()]")

# "n" is unary negation.
_PREC = {"(": 0, "+": 1, "-": 1, "*": 2, "/": 2, "%": 2, "n": 3}


def _to_rpn(src):
    """Parse src into a postfix list of ints and operator strings.

    Uses an explicit stack so deep nesting cannot hit the recursion limit.
    """
    out = []
    stack = []
    depth = 0
    need_operand = True

    for m in _TOKEN.finditer(src):
        tok = m.group()
        if need_operand:
            if tok == "-":
                stack.append("n")
            elif tok == "(":
                stack.append("(")
                depth += 1
            elif tok[0] in "0123456789":
                # Strip leading zeros so long zero runs stay convertible.
                out.append(int(tok.lstrip("0") or "0"))
                need_operand = False
            else:
                raise ValueError(f"expected a number at {m.start()}")
        elif tok in ("+", "-", "*", "/", "%"):
            prec = _PREC[tok]
            while stack and _PREC[stack[-1]] >= prec:
                out.append(stack.pop())
            stack.append(tok)
            need_operand = True
        elif depth == 0:
            raise ValueError(f"unexpected token at {m.start()}")
        elif tok == ")":
            while stack[-1] != "(":
                out.append(stack.pop())
            stack.pop()
            depth -= 1
        else:
            raise ValueError(f"expected ')' at {m.start()}")

    if need_operand or depth > 0:
        raise ValueError("unexpected end of input")
    while stack:
        out.append(stack.pop())
    return out


def _trunc_div(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def _eval_rpn(rpn):
    vals = []
    for item in rpn:
        if isinstance(item, int):
            vals.append(item)
        elif item == "n":
            vals[-1] = -vals[-1]
        else:
            b = vals.pop()
            a = vals[-1]
            if item == "+":
                r = a + b
            elif item == "-":
                r = a - b
            elif item == "*":
                r = a * b
            else:
                if b == 0:
                    raise ValueError("division by zero")
                q = _trunc_div(a, b)
                r = q if item == "/" else a - b * q
            vals[-1] = r
    return vals[0]


def eval_arith(src: str) -> int:  # raises ValueError on error
    bad = _BAD_CHAR.search(src)
    if bad:
        raise ValueError(f"unexpected character '{bad.group()}' at {bad.start()}")
    return _eval_rpn(_to_rpn(src))


if __name__ == "__main__":
    def _err(s):
        try:
            eval_arith(s)
        except ValueError as e:
            return str(e)
        return None

    assert eval_arith("2 + 3 * (4 - 1)") == 11
    assert eval_arith("-7 / 2 + 10 % 4") == -1
    assert eval_arith("2 * -3") == -6
    assert eval_arith("--4") == 4
    assert eval_arith("-2 * 3") == -6
    assert eval_arith("-7 / 2") == -3
    assert eval_arith("7 % -3") == 1
    assert eval_arith("10 - 3 - 2") == 5
    assert eval_arith("(" * 100000 + "1" + ")" * 100000) == 1
    assert eval_arith("-" * 100001 + "1") == -1
    assert _err("(1 + 2") == "unexpected end of input"
    assert _err("") == "unexpected end of input"
    assert _err("3 + 4)") == "unexpected token at 5"
    assert _err("1 2") == "unexpected token at 2"
    assert _err("(1 2") == "expected ')' at 3"
    assert _err("+1") == "expected a number at 0"
    assert _err("()") == "expected a number at 1"
    assert _err("1 / 0") == "division by zero"
    assert _err("1 / 0 +") == "unexpected end of input"
    assert _err(") a") == "unexpected character 'a' at 2"
    print("ok")
