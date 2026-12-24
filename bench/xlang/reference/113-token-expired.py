import time


def expired_tokens(tokens: list[str]) -> list[str]:
    now = time.time_ns() // 1_000_000
    out = []
    for i, tok in enumerate(tokens):
        name, sep, exp = tok.partition(":")
        if sep == "" or name == "" or exp == "" or not all("0" <= c <= "9" for c in exp):
            raise ValueError(f"bad token {i}")
        if int(exp) <= now:
            out.append(name)
    return out
