def _shift_letter(ch: str, shift: int) -> str:
    if 'A' <= ch <= 'Z':
        base = ord('A')
    else:
        base = ord('a')
    offset = (ord(ch) - base + shift) % 26
    return chr(base + offset)


def caesar_shift(text: str, shift: int) -> str:
    result = []
    for ch in text:
        if ('A' <= ch <= 'Z') or ('a' <= ch <= 'z'):
            result.append(_shift_letter(ch, shift))
        else:
            result.append(ch)
    return ''.join(result)


if __name__ == "__main__":
    assert caesar_shift('abc', 1) == 'bcd'
    assert caesar_shift('Hello, World!', 3) == 'Khoor, Zruog!'
    assert caesar_shift('xyz', 3) == 'abc'
    assert caesar_shift('abc', -1) == 'zab'
    assert caesar_shift('abc', 27) == 'bcd'
    assert caesar_shift('Hé 123!', 1) == 'Ié 123!'
    assert caesar_shift('', 5) == ''
    assert caesar_shift('ABC', -27) == 'ZAB'
    print("All tests passed.")
