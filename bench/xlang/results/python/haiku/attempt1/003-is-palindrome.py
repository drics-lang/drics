def _normalize(text: str) -> str:
    """Return text with letter case folded and whitespace characters removed."""
    return "".join(ch for ch in text.casefold() if not ch.isspace())


def is_palindrome(text: str) -> bool:
    """Return True if text reads the same forwards and backwards,
    ignoring letter case and whitespace. Every other character counts.
    The empty text is a palindrome."""
    s = _normalize(text)
    return s == s[::-1]


if __name__ == "__main__":
    assert is_palindrome('Racecar') is True
    assert is_palindrome('never odd or even') is True
    assert is_palindrome('hello') is False
    assert is_palindrome('') is True
    assert is_palindrome('   ') is True
    assert is_palindrome('a') is True
    assert is_palindrome('ab') is False
    assert is_palindrome('A man a plan a canal Panama') is True
    assert is_palindrome('a,a') is True
    assert is_palindrome('a,b') is False
    assert is_palindrome('ab ba') is True
    assert is_palindrome('Straße') is False
    print("All tests passed.")
