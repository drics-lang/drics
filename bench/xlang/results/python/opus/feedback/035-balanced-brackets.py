def is_balanced(s: str) -> bool:
    """Return True if the (), [] and {} brackets in s are balanced."""
    closer_for = {"(": ")", "[": "]", "{": "}"}
    closers = {")", "]", "}"}
    expected = []  # stack of closing brackets still needed

    for ch in s:
        if ch in closer_for:
            expected.append(closer_for[ch])
        elif ch in closers:
            if not expected or expected.pop() != ch:
                return False

    return not expected


if __name__ == "__main__":
    assert is_balanced("([]{})") is True
    assert is_balanced("(]") is False
    assert is_balanced("") is True
    assert is_balanced("([)]") is False
    assert is_balanced(")") is False
    assert is_balanced("(") is False
    assert is_balanced("a(b[c]{d}e)f") is True
    assert is_balanced("no brackets") is True
    assert is_balanced("(" * 100000 + ")" * 100000) is True
    print("All tests passed.")
