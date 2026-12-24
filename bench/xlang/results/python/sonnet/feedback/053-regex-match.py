def _parse(pattern: str):
    """Return a list of (negated, ranges, quantifier); negated None means any char."""
    n = len(pattern)
    atoms = []
    i = 0
    can_quantify = False

    def fail(message, pos):
        raise ValueError("bad pattern: %s at %d" % (message, pos))

    def member(j):
        if pattern[j] == "\\":
            if j + 1 >= n:
                fail("trailing \\", j)
            return pattern[j + 1], j + 2
        return pattern[j], j + 1

    while i < n:
        c = pattern[i]
        if c in "*+?":
            if not can_quantify:
                fail("nothing to repeat", i)
            negated, ranges, _ = atoms[-1]
            atoms[-1] = (negated, ranges, c)
            can_quantify = False
            i += 1
            continue
        if c == ".":
            atoms.append((None, (), ""))
            i += 1
        elif c == "[":
            start = i
            i += 1
            negated = False
            if i < n and pattern[i] == "^":
                negated = True
                i += 1
            ranges = []
            while True:
                if i >= n:
                    fail("unclosed [", start)
                if pattern[i] == "]":
                    break
                range_start = i
                low, i = member(i)
                high = low
                if i + 1 < n and pattern[i] == "-" and pattern[i + 1] != "]":
                    high, i = member(i + 1)
                    if ord(high) < ord(low):
                        fail("bad range", range_start)
                ranges.append((low, high))
            if not ranges:
                fail("empty class", start)
            atoms.append((negated, tuple(ranges), ""))
            i += 1
        else:
            char, i = member(i)
            atoms.append((False, ((char, char),), ""))
        can_quantify = True
    return atoms


def matches(pattern: str, text: str) -> bool:  # raises ValueError on error
    atoms = _parse(pattern)
    length = len(text)
    # reachable[j]: the atoms processed so far can match exactly text[:j]
    reachable = [True] + [False] * length

    for negated, ranges, quantifier in atoms:
        if negated is None:
            fits = [True] * length
        else:
            cache = {}
            fits = []
            for char in text:
                if char not in cache:
                    inside = any(low <= char <= high for low, high in ranges)
                    cache[char] = inside != negated
                fits.append(cache[char])

        if quantifier in ("*", "?"):
            following = reachable[:]
        else:
            following = [False] * (length + 1)

        for j in range(length):
            if fits[j]:
                if reachable[j]:
                    following[j + 1] = True
                elif quantifier in ("*", "+") and following[j]:
                    following[j + 1] = True

        reachable = following
        if not any(reachable):
            # The pattern was fully validated already, so stopping is safe.
            return False

    return reachable[length]
