def _find(parent, x):
    root = x
    while parent[root] != root:
        root = parent[root]
    while parent[x] != root:
        parent[x], x = root, parent[x]
    return root


def run_sets(n: int, commands: list[str]) -> list[str]:
    parent = list(range(n))
    size = [1] * n
    sets = n
    out = []
    arity = {"union": 2, "same": 2, "size": 1, "count": 0}
    for ln, line in enumerate(commands, 1):
        w = line.split(" ")
        if w[0] not in arity or len(w) != arity[w[0]] + 1:
            raise ValueError(f"line {ln}: bad command")
        args = []
        for a in w[1:]:
            if not (1 <= len(a) <= 9 and all("0" <= ch <= "9" for ch in a)):
                raise ValueError(f"line {ln}: bad number")
            v = int(a)
            if v >= n:
                raise ValueError(f"line {ln}: out of range")
            args.append(v)
        cmd = w[0]
        if cmd == "union":
            a, b = _find(parent, args[0]), _find(parent, args[1])
            if a != b:
                if size[a] < size[b]:
                    a, b = b, a
                parent[b] = a
                size[a] += size[b]
                sets -= 1
        elif cmd == "same":
            out.append("yes" if _find(parent, args[0]) == _find(parent, args[1]) else "no")
        elif cmd == "size":
            out.append(str(size[_find(parent, args[0])]))
        else:
            out.append(str(sets))
    return out


def groups(n: int, pairs: list[list[int]]) -> list[list[int]]:
    assert n >= 0
    for p in pairs:
        assert len(p) == 2 and 0 <= p[0] < n and 0 <= p[1] < n
    parent = list(range(n))
    for a, b in pairs:
        ra, rb = _find(parent, a), _find(parent, b)
        if ra != rb:
            parent[max(ra, rb)] = min(ra, rb)
    by_root = {}
    out = []
    for v in range(n):
        r = _find(parent, v)
        if r not in by_root:
            by_root[r] = []
            out.append(by_root[r])
        by_root[r].append(v)
    return out
