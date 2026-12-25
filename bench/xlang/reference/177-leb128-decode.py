MAX = 2**53 - 1


def leb128_decode(data: list[int]) -> list[int]:
    for i, b in enumerate(data):
        if not 0 <= b <= 255:
            raise ValueError(f"bad byte at {i}")
    out = []
    i = 0
    while i < len(data):
        start = i
        value = 0
        shift = 0
        while True:
            if i >= len(data):
                raise ValueError("truncated")
            b = data[i]
            i += 1
            value += (b % 128) << shift
            shift += 7
            if b < 128:
                break
        if value > MAX:
            raise ValueError(f"overflow at {start}")
        out.append(value)
    return out
