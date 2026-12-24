def is_palindrome(text: str) -> bool:
    """Return True if text is a palindrome, ignoring case and space characters.

    Only the space character ' ' is removed; every other character counts.
    """
    cleaned = text.replace(" ", "").casefold()
    return cleaned == cleaned[::-1]


if __name__ == "__main__":
    assert is_palindrome("Racecar")
    assert is_palindrome("never odd or even")
    assert is_palindrome("")
    assert is_palindrome("   ")
    assert not is_palindrome("hello")
    assert not is_palindrome("Madam, I'm Adam")
    assert not is_palindrome("ab\ta b")
    print("All tests passed.")
