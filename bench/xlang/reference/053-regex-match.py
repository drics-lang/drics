def _parse(p):
    atoms, i, n = [], 0, len(p)
    while i < n:
        c = p[i]
        if c in "*+?":
            if not atoms or atoms[-1][1] is not None:
                raise ValueError(f"bad pattern: nothing to repeat at {i}")
            atoms[-1] = (atoms[-1][0], c)
            i += 1
            continue
        if c == "\\":
            if i + 1 >= n:
                raise ValueError(f"bad pattern: trailing \\ at {i}")
            ch = p[i + 1]
            atoms.append(((lambda x, ch=ch: x == ch), None))
            i += 2
        elif c == ".":
            atoms.append(((lambda x: True), None))
            i += 1
        elif c == "[":
            start, i = i, i + 1
            neg = i < n and p[i] == "^"
            if neg:
                i += 1
            members = []  # list of (lo, hi)
            closed = False
            while i < n:
                if p[i] == "]":
                    closed = True
                    i += 1
                    break
                mpos = i
                if p[i] == "\\":
                    if i + 1 >= n:
                        raise ValueError(f"bad pattern: trailing \\ at {i}")
                    lo = p[i + 1]; i += 2
                else:
                    lo = p[i]; i += 1
                if i < n and p[i] == "-" and i + 1 < n and p[i + 1] != "]":
                    i += 1
                    if p[i] == "\\":
                        if i + 1 >= n:
                            raise ValueError(f"bad pattern: trailing \\ at {i}")
                        hi = p[i + 1]; i += 2
                    else:
                        hi = p[i]; i += 1
                    if ord(hi) < ord(lo):
                        raise ValueError(f"bad pattern: bad range at {mpos}")
                    members.append((lo, hi))
                else:
                    members.append((lo, lo))
            if not closed:
                raise ValueError(f"bad pattern: unclosed [ at {start}")
            if not members:
                raise ValueError(f"bad pattern: empty class at {start}")
            atoms.append(((lambda x, ms=tuple(members), neg=neg:
                           any(a <= x <= b for a, b in ms) != neg), None))
        else:
            atoms.append(((lambda x, ch=c: x == ch), None))
            i += 1
    return atoms


def matches(pattern: str, text: str) -> bool:
    atoms = _parse(pattern)
    n, m = len(atoms), len(text)
    # ok[i][j]: atoms[i:] match text[j:]
    ok = [[False] * (m + 1) for _ in range(n + 1)]
    ok[n][m] = True
    for i in range(n - 1, -1, -1):
        f, q = atoms[i]
        for j in range(m, -1, -1):
            one = j < m and f(text[j])
            if q is None:
                r = one and ok[i + 1][j + 1]
            elif q == "?":
                r = ok[i + 1][j] or (one and ok[i + 1][j + 1])
            elif q == "*":
                r = ok[i + 1][j] or (one and ok[i][j + 1])
            else:  # +
                r = one and (ok[i + 1][j + 1] or ok[i][j + 1])
            ok[i][j] = r
    return ok[0][0]
