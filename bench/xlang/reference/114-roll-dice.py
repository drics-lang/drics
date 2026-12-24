import random


def roll_dice(count: int, sides: int) -> list[int]:
    if count < 0:
        raise ValueError("bad count")
    if sides < 1:
        raise ValueError("bad sides")
    return [random.randint(1, sides) for _ in range(count)]
