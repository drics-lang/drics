import re

_INTEGER = re.compile(r"([+-]?)([0-9]+)")


def parse_numbers(text: str) -> list[int]:  # raises ValueError on error
    if not text.strip(" "):
        return []
    return [_parse_item(part.strip(" ")) for part in text.split(",")]


def _parse_item(item: str) -> int:
    match = _INTEGER.fullmatch(item)
    if match:
        sign, digits = match.groups()
        digits = digits.lstrip("0") or "0"
        # The length check avoids int()'s limit on very long strings.
        if len(digits) <= 19:
            value = -int(digits) if sign == "-" else int(digits)
            if -(2**63) <= value < 2**63:
                return value
    raise ValueError("invalid number: " + item)
