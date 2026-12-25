def canonical_codes(lengths: dict[str, int]) -> dict[str, str]:
    if not lengths:
        raise ValueError("no symbols")
    syms = sorted(lengths)
    for s in syms:
        if len(s) != 1:
            raise ValueError(f"bad symbol {s}")
    for s in syms:
        if not 1 <= lengths[s] <= 30:
            raise ValueError(f"bad length for {s}")
    if sum(1 << (30 - lengths[s]) for s in syms) > 1 << 30:
        raise ValueError("over-subscribed")
    order = sorted(syms, key=lambda s: (lengths[s], s))
    out = {}
    code = 0
    prev = lengths[order[0]]
    for k, s in enumerate(order):
        if k > 0:
            code = (code + 1) << (lengths[s] - prev)
        prev = lengths[s]
        out[s] = format(code, "b").zfill(prev)
    return out


def decode_canonical(bits: str, lengths: dict[str, int]) -> str:
    codes = canonical_codes(lengths)
    for i, c in enumerate(bits):
        if c not in "01":
            raise ValueError(f"bad bit at {i}")
    back = {v: k for k, v in codes.items()}
    longest = max(len(v) for v in codes.values())
    out = []
    start = 0
    cur = ""
    for i, c in enumerate(bits):
        if cur == "":
            start = i
        cur += c
        if cur in back:
            out.append(back[cur])
            cur = ""
        elif len(cur) >= longest:
            raise ValueError(f"invalid code at {start}")
    if cur != "":
        raise ValueError(f"truncated at {start}")
    return "".join(out)
