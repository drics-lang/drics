def _tdiv(a: int, b: int) -> int:
    # C-style division: truncate toward zero.
    q = abs(a) // abs(b)
    if (a < 0) != (b < 0):
        q = -q
    return q


def _trem(a: int, b: int) -> int:
    # C-style remainder: sign follows the dividend.
    r = abs(a) % abs(b)
    if a < 0:
        r = -r
    return r


_BIN_PREC = {"+": 1, "-": 1, "*": 2, "/": 2, "%": 2}
_NEG_PREC = 3
_ALLOWED = set("0123456789 +-*/%()")


def _tokenize(src: str):
    toks = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c == " ":
            i += 1
            continue
        if "0" <= c <= "9":
            j = i
            while j < n and "0" <= src[j] <= "9":
                j += 1
            toks.append(("num", int(src[i:j]), i))
            i = j
            continue
        toks.append(("op", c, i))
        i += 1
    return toks


def _to_rpn(tokens):
    out = []
    ops = []
    expect_operand = True
    depth = 0

    for kind, val, pos in tokens:
        if expect_operand:
            if kind == "num":
                out.append(("num", val))
                expect_operand = False
            elif kind == "op" and val == "-":
                ops.append("neg")
            elif kind == "op" and val == "(":
                ops.append("(")
                depth += 1
            else:
                raise ValueError(f"expected a number at {pos}")
        else:
            if kind == "op" and val in _BIN_PREC:
                p = _BIN_PREC[val]
                while ops and ops[-1] != "(":
                    top_prec = _NEG_PREC if ops[-1] == "neg" else _BIN_PREC[ops[-1]]
                    if top_prec >= p:
                        out.append(ops.pop())
                    else:
                        break
                ops.append(val)
                expect_operand = True
            elif kind == "op" and val == ")":
                if depth == 0:
                    raise ValueError(f"unexpected token at {pos}")
                while ops[-1] != "(":
                    out.append(ops.pop())
                ops.pop()
                depth -= 1
            else:
                if depth > 0:
                    raise ValueError(f"expected ')' at {pos}")
                raise ValueError(f"unexpected token at {pos}")

    if expect_operand or depth > 0:
        raise ValueError("unexpected end of input")
    while ops:
        out.append(ops.pop())
    return out


def _eval_rpn(rpn) -> int:
    st = []
    for item in rpn:
        if isinstance(item, tuple):
            st.append(item[1])
        elif item == "neg":
            st.append(-st.pop())
        else:
            b = st.pop()
            a = st.pop()
            if item == "+":
                st.append(a + b)
            elif item == "-":
                st.append(a - b)
            elif item == "*":
                st.append(a * b)
            elif item == "/":
                if b == 0:
                    raise ValueError("division by zero")
                st.append(_tdiv(a, b))
            elif item == "%":
                if b == 0:
                    raise ValueError("division by zero")
                st.append(_trem(a, b))
    return st[0]


def eval_arith(src: str) -> int:  # raises ValueError on error
    for pos, ch in enumerate(src):
        if ch not in _ALLOWED:
            raise ValueError(f"unexpected character '{ch}' at {pos}")
    tokens = _tokenize(src)
    rpn = _to_rpn(tokens)
    return _eval_rpn(rpn)


if __name__ == "__main__":
    assert eval_arith("2 + 3 * (4 - 1)") == 11
    assert eval_arith("-7 / 2 + 10 % 4") == -1
    assert eval_arith("2 * -3") == -6
    assert eval_arith("--4") == 4
    assert eval_arith("-2 * 3") == -6
    assert eval_arith("7 % -3") == 1
    assert eval_arith("-7 / 2") == -3

    cases = {
        "(1 + 2": "unexpected end of input",
        "": "unexpected end of input",
        "   ": "unexpected end of input",
        "3 + 4)": "unexpected token at 5",
        "1 2": "unexpected token at 2",
        "(1 2)": "expected ')' at 3",
        "1 + )": "expected a number at 4",
        "1 + a": "unexpected character 'a' at 4",
        "1 / (2 - 2)": "division by zero",
        "1 / 0 + )": "expected a number at 8",
    }
    for text, msg in cases.items():
        try:
            eval_arith(text)
        except ValueError as e:
            assert str(e) == msg, (text, str(e), msg)
        else:
            raise AssertionError(f"no error for {text!r}")
    print("all tests passed")
