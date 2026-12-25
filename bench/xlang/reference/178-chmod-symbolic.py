def apply_chmod(mode: int, spec: str) -> int:
    assert 0 <= mode <= 511
    for n, clause in enumerate(spec.split(","), 1):
        i = 0
        who = ""
        while i < len(clause) and clause[i] in "ugoa":
            who += clause[i]
            i += 1
        if i >= len(clause) or clause[i] not in "+-=":
            raise ValueError(f"bad clause {n}")
        op = clause[i]
        perms = clause[i + 1:]
        if any(c not in "rwx" for c in perms):
            raise ValueError(f"bad clause {n}")
        if who == "" or "a" in who:
            who = "ugo"
        bits = (4 if "r" in perms else 0) + (2 if "w" in perms else 0) + (1 if "x" in perms else 0)
        for c, shift in (("u", 6), ("g", 3), ("o", 0)):
            if c not in who:
                continue
            if op == "+":
                mode |= bits << shift
            elif op == "-":
                mode &= ~(bits << shift) & 511
            else:
                mode = (mode & ~(7 << shift) & 511) | (bits << shift)
    return mode
