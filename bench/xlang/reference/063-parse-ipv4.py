def parse_ipv4(text: str) -> int:
    parts = text.split(".")
    if len(parts) != 4:
        raise ValueError("expected 4 parts")
    total = 0
    for k, p in enumerate(parts, 1):
        if p == "":
            raise ValueError(f"empty part {k}")
        if any(not ("0" <= c <= "9") for c in p):
            raise ValueError(f"bad character in part {k}")
        if len(p) > 1 and p[0] == "0":
            raise ValueError(f"leading zero in part {k}")
        if len(p) > 3 or int(p) > 255:
            raise ValueError(f"part {k} out of range")
        total = total * 256 + int(p)
    return total
