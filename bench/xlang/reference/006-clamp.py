def clamp(value: int, low: int, high: int) -> int:
    assert low <= high
    return low if value < low else high if value > high else value
