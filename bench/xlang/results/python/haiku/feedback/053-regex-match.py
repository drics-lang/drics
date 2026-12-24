def _any_char(c):
    return True


def _make_lit(x):
    def pred(c, x=x):
        return c == x
    return pred


def _make_class(ranges, neg):
    ranges = tuple(ranges)

    def pred(c, ranges=ranges, neg=neg):
        x = ord(c)
        inside = False
        for a, b in ranges:
            if a <= x <= b:
                inside = True
                break
        return inside != neg
    return pred


def _parse_class(p, s):
    """Parse a class starting at position s (the '['). Return (pred, next_index)."""
    n = len(p)
    j = s + 1
    neg = False
    if j < n and p[j] == '^':
        neg = True
        j += 1
    ranges = []
    while True:
        if j >= n:
            raise ValueError(f"bad pattern: unclosed [ at {s}")
        if p[j] == ']':
            if not ranges:
                raise ValueError(f"bad pattern: empty class at {s}")
            return _make_class(ranges, neg), j + 1
        start_pos = j
        if p[j] == '\\':
            if j + 1 >= n:
                raise ValueError(f"bad pattern: trailing \\ at {j}")
            lo_c = p[j + 1]
            j += 2
        else:
            lo_c = p[j]
            j += 1
        if j + 1 < n and p[j] == '-' and p[j + 1] != ']':
            k = j + 1
            if p[k] == '\\':
                if k + 1 >= n:
                    raise ValueError(f"bad pattern: trailing \\ at {k}")
                hi_c = p[k + 1]
                k += 2
            else:
                hi_c = p[k]
                k += 1
            if ord(hi_c) < ord(lo_c):
                raise ValueError(f"bad pattern: bad range at {start_pos}")
            ranges.append((ord(lo_c), ord(hi_c)))
            j = k
        else:
            ranges.append((ord(lo_c), ord(lo_c)))


def _parse(p):
    """Return a list of [pred, lo, hi] atoms; hi is None for unbounded."""
    atoms = []
    n = len(p)
    i = 0
    prev_atom = False
    quant = {'*': (0, None), '+': (1, None), '?': (0, 1)}
    while i < n:
        ch = p[i]
        if ch in quant:
            if not prev_atom:
                raise ValueError(f"bad pattern: nothing to repeat at {i}")
            lo, hi = quant[ch]
            atoms[-1][1] = lo
            atoms[-1][2] = hi
            prev_atom = False
            i += 1
            continue
        if ch == '.':
            pred = _any_char
            i += 1
        elif ch == '\\':
            if i + 1 >= n:
                raise ValueError(f"bad pattern: trailing \\ at {i}")
            pred = _make_lit(p[i + 1])
            i += 2
        elif ch == '[':
            pred, i = _parse_class(p, i)
        else:
            pred = _make_lit(ch)
            i += 1
        atoms.append([pred, 1, 1])
        prev_atom = True
    return atoms


def matches(pattern: str, text: str) -> bool:
    atoms = _parse(pattern)
    n = len(text)
    # cur[e] is True if text[:e] can be matched by the atoms processed so far.
    cur = [False] * (n + 1)
    cur[0] = True
    for pred, lo, hi in atoms:
        ok = [pred(c) for c in text]
        # r[s]: first index >= s where the atom does not match (or n).
        r = [n] * (n + 1)
        for s in range(n - 1, -1, -1):
            r[s] = r[s + 1] if ok[s] else s
        diff = [0] * (n + 2)
        for s in range(n + 1):
            if not cur[s]:
                continue
            upper = r[s]
            if hi is not None and s + hi < upper:
                upper = s + hi
            low = s + lo
            if low <= upper:
                diff[low] += 1
                diff[upper + 1] -= 1
        new = [False] * (n + 1)
        acc = 0
        for e in range(n + 1):
            acc += diff[e]
            new[e] = acc > 0
        cur = new
        if not any(cur):
            return False
    return cur[n]


if __name__ == "__main__":
    assert matches('[a-z_][a-z0-9_]*', 'max_value2') is True
    assert matches('colou?r\\.', 'color.') is True
    assert matches('colou?r\\.', 'colour.') is True
    assert matches('colou?r\\.', 'color') is False
    assert matches('a', 'ab') is False
    assert matches('', '') is True
    assert matches('', 'a') is False
    assert matches('a*c', 'a' * 40 + 'c') is True
    assert matches('a*' * 15 + 'c', 'a' * 40) is False
    assert matches('[^a-c]', 'd') is True
    assert matches('[-a]', '-') is True
    assert matches('[a-]', 'a') is True
    assert matches('[\\]]', ']') is True
    try:
        matches('a**', 'aa')
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == 'bad pattern: nothing to repeat at 2'
    try:
        matches('[z-a]', 'b')
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == 'bad pattern: bad range at 1'
    try:
        matches('[]', 'a')
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == 'bad pattern: empty class at 0'
    print("all tests passed")
