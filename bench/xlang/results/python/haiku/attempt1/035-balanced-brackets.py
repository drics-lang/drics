def is_balanced(s: str) -> bool:
    pairs = {')': '(', ']': '[', '}': '{'}
    openers = set(pairs.values())
    stack = []
    for ch in s:
        if ch in openers:
            stack.append(ch)
        elif ch in pairs:
            if not stack or stack[-1] != pairs[ch]:
                return False
            stack.pop()
    return not stack


if __name__ == "__main__":
    assert is_balanced('([]{})') is True
    assert is_balanced('(]') is False
    assert is_balanced('') is True
    assert is_balanced('(') is False
    assert is_balanced(')') is False
    assert is_balanced('([)]') is False
    assert is_balanced('{[()()]}') is True
    assert is_balanced('a(b[c]d){e}') is True
    assert is_balanced('((') is False
    assert is_balanced('x]') is False
    print("All tests passed.")
