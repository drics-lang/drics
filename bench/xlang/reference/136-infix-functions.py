ARITY = {"abs": (1, 1), "max": (1, None), "min": (1, None), "gcd": (2, 2), "clamp": (3, 3)}
BOUND = 10 ** 15


def _tokens(src):
    toks, i = [], 0
    for k, c in enumerate(src):
        if not (c == " " or "0" <= c <= "9" or "a" <= c <= "z" or c in "+-*/^(),"):
            raise ValueError(f"bad character at {k}")
    while i < len(src):
        c = src[i]
        if c == " ":
            i += 1
        elif "0" <= c <= "9" or "a" <= c <= "z":
            j = i
            digit = "0" <= c <= "9"
            while j < len(src) and (("0" <= src[j] <= "9") if digit else ("a" <= src[j] <= "z")):
                j += 1
            toks.append(src[i:j])
            i = j
        else:
            toks.append(c)
            i += 1
    return toks


def _arity_ok(name, k):
    lo, hi = ARITY[name]
    return k >= lo and (hi is None or k <= hi)


def to_rpn(src: str) -> list[str]:
    toks = _tokens(src)
    pos = 0
    out = []

    def syntax():
        return ValueError("syntax error")

    def peek():
        return toks[pos] if pos < len(toks) else None

    def expr():
        nonlocal pos
        term()
        while peek() in ("+", "-"):
            op = toks[pos]
            pos += 1
            term()
            out.append(op)

    def term():
        nonlocal pos
        unary()
        while peek() in ("*", "/"):
            op = toks[pos]
            pos += 1
            unary()
            out.append(op)

    def unary():
        nonlocal pos
        if peek() == "-":
            pos += 1
            unary()
            out.append("neg")
        else:
            power()

    def power():
        nonlocal pos
        atom()
        if peek() == "^":
            pos += 1
            unary()
            out.append("^")

    def atom():
        nonlocal pos
        t = peek()
        if t is None:
            raise syntax()
        if "0" <= t[0] <= "9":
            pos += 1
            out.append(str(int(t)))
        elif "a" <= t[0] <= "z":
            if t not in ARITY:
                raise ValueError(f"unknown function {t}")
            pos += 1
            if peek() != "(":
                raise syntax()
            pos += 1
            k = 0
            if peek() == ")":
                pos += 1
            else:
                while True:
                    expr()
                    k += 1
                    if peek() == ",":
                        pos += 1
                        continue
                    if peek() == ")":
                        pos += 1
                        break
                    raise syntax()
            if not _arity_ok(t, k):
                raise ValueError(f"wrong arity for {t}")
            out.append(f"{t}/{k}")
        elif t == "(":
            pos += 1
            expr()
            if peek() != ")":
                raise syntax()
            pos += 1
        else:
            raise syntax()

    expr()
    if pos != len(toks):
        raise syntax()
    return out


def _chk(v):
    if abs(v) > BOUND:
        raise ValueError("overflow")
    return v


def _pow(a, b):
    if b < 0:
        raise ValueError("negative exponent")
    if a in (0, 1):
        return 1 if b == 0 else a
    if a == -1:
        return 1 if b % 2 == 0 else -1
    r = 1
    for _ in range(b):
        r *= a
        if abs(r) > BOUND:
            raise ValueError("overflow")
    return r


def _gcd(a, b):
    a, b = abs(a), abs(b)
    while b:
        a, b = b, a % b
    return a


def _int_tok(t):
    body = t[1:] if t.startswith("-") else t
    return body != "" and all("0" <= c <= "9" for c in body)


def eval_rpn(tokens: list[str]) -> int:
    st = []

    def pop(k):
        if len(st) < k:
            raise ValueError("stack underflow")
        vals = st[len(st) - k:]
        del st[len(st) - k:]
        return vals

    for t in tokens:
        if _int_tok(t):
            st.append(_chk(int(t)))
        elif t in ("+", "-", "*", "/", "^"):
            a, b = pop(2)
            if t == "+":
                r = a + b
            elif t == "-":
                r = a - b
            elif t == "*":
                r = a * b
            elif t == "/":
                if b == 0:
                    raise ValueError("division by zero")
                q = abs(a) // abs(b)
                r = q if (a >= 0) == (b >= 0) else -q
            else:
                r = _pow(a, b)
            st.append(_chk(r))
        elif t == "neg":
            (a,) = pop(1)
            st.append(-a)
        else:
            name, slash, k = t.partition("/")
            if not slash or name not in ARITY or not k or not all("0" <= c <= "9" for c in k):
                raise ValueError(f"bad token {t}")
            k = int(k)
            if not _arity_ok(name, k):
                raise ValueError(f"wrong arity for {name}")
            vals = pop(k)
            if name == "abs":
                r = abs(vals[0])
            elif name == "max":
                r = max(vals)
            elif name == "min":
                r = min(vals)
            elif name == "gcd":
                r = _gcd(vals[0], vals[1])
            else:
                r = min(max(vals[0], vals[1]), vals[2])
            st.append(r)
    if len(st) != 1:
        raise ValueError(f"stack has {len(st)} values")
    return st[0]


def calc(src: str) -> int:
    return eval_rpn(to_rpn(src))
