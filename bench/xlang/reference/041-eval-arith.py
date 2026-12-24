def _tdiv(a, b):
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


def eval_arith(src: str) -> int:
    for i, c in enumerate(src):
        if not (c in "0123456789 +-*/%()"):
            raise ValueError(f"unexpected character '{c}' at {i}")
    toks, i = [], 0
    while i < len(src):
        c = src[i]
        if c == " ":
            i += 1
        elif c.isdigit():
            j = i
            while j < len(src) and src[j] in "0123456789":
                j += 1
            toks.append(("num", int(src[i:j]), i))
            i = j
        else:
            toks.append((c, 0, i))
            i += 1

    def unary(at):
        if at >= len(toks):
            raise ValueError("unexpected end of input")
        k, v, p = toks[at]
        if k == "-":
            node, nxt = unary(at + 1)
            return ("neg", node), nxt
        if k == "num":
            return ("num", v), at + 1
        if k == "(":
            node, nxt = expr(at + 1)
            if nxt >= len(toks):
                raise ValueError("unexpected end of input")
            if toks[nxt][0] != ")":
                raise ValueError(f"expected ')' at {toks[nxt][2]}")
            return node, nxt + 1
        raise ValueError(f"expected a number at {p}")

    def term(at):
        node, at = unary(at)
        while at < len(toks) and toks[at][0] in ("*", "/", "%"):
            op = toks[at][0]
            right, at = unary(at + 1)
            node = (op, node, right)
        return node, at

    def expr(at):
        node, at = term(at)
        while at < len(toks) and toks[at][0] in ("+", "-"):
            op = toks[at][0]
            right, at = term(at + 1)
            node = (op, node, right)
        return node, at

    node, at = expr(0)
    if at < len(toks):
        raise ValueError(f"unexpected token at {toks[at][2]}")

    def ev(n):
        if n[0] == "num":
            return n[1]
        if n[0] == "neg":
            return -ev(n[1])
        a, b = ev(n[1]), ev(n[2])
        if n[0] == "+":
            return a + b
        if n[0] == "-":
            return a - b
        if n[0] == "*":
            return a * b
        if b == 0:
            raise ValueError("division by zero")
        q = _tdiv(a, b)
        return q if n[0] == "/" else a - b * q
    return ev(node)
