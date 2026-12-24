import re


def rpn_big(src: str) -> str:
    st = []
    for n, tok in enumerate(src.split(), 1):
        if re.fullmatch(r"-?[0-9]+", tok):
            st.append(int(tok))
        elif tok in ("+", "-", "*"):
            if len(st) < 2:
                raise ValueError(f"token {n}: stack underflow")
            b, a = st.pop(), st.pop()
            st.append(a + b if tok == "+" else a - b if tok == "-" else a * b)
        else:
            raise ValueError(f"token {n}: bad token: {tok}")
    if not st:
        raise ValueError("empty expression")
    if len(st) > 1:
        raise ValueError(f"leftover values: {len(st)}")
    return str(st[0])
