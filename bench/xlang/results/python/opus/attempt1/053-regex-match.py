def _parse(pattern):
    """Return a list of (kind, value, quantifier) atoms.

    kind is "any", "lit" (value: character) or "class"
    (value: (negated, tuple of (low, high) code ranges)).
    """
    n = len(pattern)
    atoms = []
    can_repeat = False
    i = 0

    def member(pos):
        # Read one class member; return (code, next position).
        if pattern[pos] == "\\":
            if pos + 1 >= n:
                raise ValueError("bad pattern: trailing \\ at %d" % pos)
            return ord(pattern[pos + 1]), pos + 2
        return ord(pattern[pos]), pos + 1

    while i < n:
        c = pattern[i]
        if c in "*+?":
            if not can_repeat:
                raise ValueError("bad pattern: nothing to repeat at %d" % i)
            kind, value, _ = atoms[-1]
            atoms[-1] = (kind, value, c)
            can_repeat = False
            i += 1
            continue

        can_repeat = True
        if c == ".":
            atoms.append(("any", None, ""))
            i += 1
        elif c == "\\":
            if i + 1 >= n:
                raise ValueError("bad pattern: trailing \\ at %d" % i)
            atoms.append(("lit", pattern[i + 1], ""))
            i += 2
        elif c == "[":
            start = i
            i += 1
            negated = i < n and pattern[i] == "^"
            if negated:
                i += 1
            if i < n and pattern[i] == "]":
                raise ValueError("bad pattern: empty class at %d" % start)
            ranges = []
            while i < n and pattern[i] != "]":
                first = i
                low, i = member(i)
                high = low
                if i + 1 < n and pattern[i] == "-" and pattern[i + 1] != "]":
                    high, i = member(i + 1)
                    if high < low:
                        raise ValueError(
                            "bad pattern: bad range at %d" % first)
                ranges.append((low, high))
            if i >= n:
                raise ValueError("bad pattern: unclosed [ at %d" % start)
            i += 1
            atoms.append(("class", (negated, tuple(ranges)), ""))
        else:
            atoms.append(("lit", c, ""))
            i += 1
    return atoms


def matches(pattern: str, text: str) -> bool:
    atoms = _parse(pattern)

    # Simulate an NFA with a bit set: bit i means "about to match atom i";
    # bit len(atoms) is the accepting state.
    any_mask = 0
    literals = {}
    classes = {}
    skip = 0  # atoms that may match nothing: * and ?
    loop = 0  # atoms that may repeat: * and +
    for index, (kind, value, quantifier) in enumerate(atoms):
        bit = 1 << index
        if kind == "any":
            any_mask |= bit
        elif kind == "lit":
            literals[value] = literals.get(value, 0) | bit
        else:
            classes[value] = classes.get(value, 0) | bit
        if quantifier and quantifier in "*?":
            skip |= bit
        if quantifier and quantifier in "*+":
            loop |= bit

    def close(states):
        # The addition carries each state through its run of skippable atoms.
        return states | ((skip + (states & skip)) ^ skip)

    char_masks = {}
    states = close(1)
    for ch in text:
        mask = char_masks.get(ch)
        if mask is None:
            mask = any_mask | literals.get(ch, 0)
            code = ord(ch)
            for (negated, ranges), bits in classes.items():
                inside = any(low <= code <= high for low, high in ranges)
                if inside != negated:
                    mask |= bits
            char_masks[ch] = mask
        hit = states & mask
        if not hit:
            return False
        states = close((hit << 1) | (hit & loop))

    return bool((states >> len(atoms)) & 1)


if __name__ == "__main__":
    def error(pattern):
        try:
            matches(pattern, "")
        except ValueError as exc:
            return str(exc)
        return None

    assert matches("[a-z_][a-z0-9_]*", "max_value2")
    assert matches("colou?r\\.", "color.")
    assert not matches("a", "ab")
    assert matches("", "") and not matches("", "a")
    assert not matches("a*" * 15 + "c", "a" * 40)
    assert matches("a*" * 15 + "c", "a" * 40 + "c")
    assert matches("a?b+c*", "bbb") and not matches("a?b+c*", "a")
    assert matches("[-a][a-][^a-c]", "--d")
    assert matches("[\\[-\\]]+", "[\\]")
    assert matches(".", "\n")
    assert error("a**") == "bad pattern: nothing to repeat at 2"
    assert error("*") == "bad pattern: nothing to repeat at 0"
    assert error("ab\\") == "bad pattern: trailing \\ at 2"
    assert error("[a\\") == "bad pattern: trailing \\ at 2"
    assert error("[xz-a") == "bad pattern: bad range at 2"
    assert error("a[b-") == "bad pattern: unclosed [ at 1"
    assert error("[^]") == "bad pattern: empty class at 0"
    print("ok")
