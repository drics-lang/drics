def caesar_shift(text: str, shift: int) -> str:
    def shift_char(char: str) -> str:
        if "a" <= char <= "z":
            base = ord("a")
        elif "A" <= char <= "Z":
            base = ord("A")
        else:
            return char
        return chr((ord(char) - base + shift) % 26 + base)

    return "".join(shift_char(char) for char in text)
