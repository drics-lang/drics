def parse_time12(text: str) -> int | None:
    head, colon, rest = text.partition(":")
    if not colon or not (1 <= len(head) <= 2) or not all("0" <= c <= "9" for c in head):
        return None
    hour = int(head)
    if not 1 <= hour <= 12:
        return None
    if len(rest) != 5 or rest[2] != " ":
        return None
    mm, suffix = rest[:2], rest[3:].upper()
    if not all("0" <= c <= "9" for c in mm) or int(mm) > 59:
        return None
    if suffix not in ("AM", "PM"):
        return None
    h = hour % 12 + (12 if suffix == "PM" else 0)
    return h * 60 + int(mm)
