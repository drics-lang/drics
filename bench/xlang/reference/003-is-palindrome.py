def is_palindrome(text: str) -> bool:
    s = text.replace(" ", "").lower()
    return s == s[::-1]
