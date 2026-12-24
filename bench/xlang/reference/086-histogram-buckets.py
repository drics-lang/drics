def histogram(values: list[int], width: int) -> dict[int, int]:
    assert width > 0
    out: dict[int, int] = {}
    for v in values:
        b = (v // width) * width
        out[b] = out.get(b, 0) + 1
    return out
