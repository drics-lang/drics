from dataclasses import dataclass


@dataclass
class Token:
    offset: int
    length: int
    next: str


def lz_compress(text: str, window: int) -> list[Token]:
    assert window >= 1
    n = len(text)
    out = []
    i = 0
    while i < n:
        best_len, best_off = 0, 0
        limit = n - i - 1
        for d in range(1, min(window, i) + 1):
            L = 0
            while L < limit and text[i + L] == text[i - d + L]:
                L += 1
            if L > best_len:
                best_len, best_off = L, d
        out.append(Token(best_off, best_len, text[i + best_len]))
        i += best_len + 1
    return out


def lz_decompress(tokens: list[Token]) -> str:
    out = []
    for k, t in enumerate(tokens):
        if len(t.next) != 1 or t.length < 0 or t.offset < 0 or (t.offset == 0) != (t.length == 0):
            raise ValueError(f"bad token at {k}")
        if t.offset > len(out):
            raise ValueError(f"bad offset at {k}")
        for _ in range(t.length):
            out.append(out[-t.offset])
        out.append(t.next)
    return "".join(out)
