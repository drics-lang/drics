import re


def eval_rpn(expr: str) -> int:
    toks = expr.split()
    if not toks:
        raise ValueError("empty expression")
    st = []
    for t in toks:
        if t in ("+", "-", "*", "/"):
            if len(st) < 2:
                raise ValueError("stack underflow")
            b, a = st.pop(), st.pop()
            if t == "+":
                st.append(a + b)
            elif t == "-":
                st.append(a - b)
            elif t == "*":
                st.append(a * b)
            else:
                if b == 0:
                    raise ValueError("division by zero")
                q = abs(a) // abs(b)
                st.append(q if (a >= 0) == (b >= 0) else -q)
        elif re.fullmatch(r"[+-]?[0-9]+", t):
            st.append(int(t))
        else:
            raise ValueError("invalid token: " + t)
    if len(st) != 1:
        raise ValueError("leftover values")
    return st[0]
