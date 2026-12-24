from dataclasses import dataclass


@dataclass
class Span:
    lo: str
    hi: str


@dataclass
class Lit:
    ch: str


@dataclass
class AnyOne:
    pass


@dataclass
class Star:
    pass


@dataclass
class Globstar:
    pass


@dataclass
class Class:
    negated: bool
    spans: list[Span]


Tok = Lit | AnyOne | Star | Globstar | Class


def compile_glob(pat: str) -> list[Tok]:
    toks = []
    i = 0
    n = len(pat)
    while i < n:
        c = pat[i]
        if c == "*":
            j = i
            while j < n and pat[j] == "*":
                j += 1
            toks.append(Star() if j - i == 1 else Globstar())
            i = j
        elif c == "?":
            toks.append(AnyOne())
            i += 1
        elif c == "\\":
            if i + 1 >= n:
                raise ValueError("trailing backslash")
            toks.append(Lit(pat[i + 1]))
            i += 2
        elif c == "[":
            start = i
            j = i + 1
            neg = False
            if j < n and pat[j] == "!":
                neg = True
                j += 1
            k = pat.find("]", j)
            if k < 0:
                raise ValueError(f"unclosed class at {start}")
            body = pat[j:k]
            if body == "":
                raise ValueError(f"empty class at {start}")
            spans = []
            m = 0
            while m < len(body):
                if m + 2 < len(body) and body[m + 1] == "-":
                    lo, hi = body[m], body[m + 2]
                    if lo > hi:
                        raise ValueError(f"bad range at {j + m}")
                    spans.append(Span(lo, hi))
                    m += 3
                else:
                    spans.append(Span(body[m], body[m]))
                    m += 1
            toks.append(Class(neg, spans))
            i = k + 1
        else:
            toks.append(Lit(c))
            i += 1
    return toks


def _one(t, c):
    if isinstance(t, Lit):
        return t.ch == c
    if c == "/":
        return False
    if isinstance(t, AnyOne):
        return True
    hit = any(s.lo <= c <= s.hi for s in t.spans)
    return hit != t.negated


def match_tokens(toks: list[Tok], path: str) -> bool:
    n, m = len(toks), len(path)
    # ok[j] for the current token index i: does toks[i:] match path[j:]?
    nxt = [False] * (m + 1)
    nxt[m] = True
    for i in range(n - 1, -1, -1):
        t = toks[i]
        cur = [False] * (m + 1)
        for j in range(m, -1, -1):
            if isinstance(t, Globstar):
                cur[j] = nxt[j] or (j < m and cur[j + 1])
            elif isinstance(t, Star):
                cur[j] = nxt[j] or (j < m and path[j] != "/" and cur[j + 1])
            else:
                cur[j] = j < m and _one(t, path[j]) and nxt[j + 1]
        nxt = cur
    return nxt[0]


def glob_filter(pat: str, paths: list[str]) -> list[str]:
    toks = compile_glob(pat)
    return [p for p in paths if match_tokens(toks, p)]
