def is_palindrome(text: str) -> bool:
    """Return True if text is a palindrome, ignoring case and space characters."""
    cleaned = text.replace(" ", "").casefold()
    return cleaned == cleaned[::-1]
