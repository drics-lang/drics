from enum import Enum, auto


class Weekday(Enum):
    MONDAY = auto()
    TUESDAY = auto()
    WEDNESDAY = auto()
    THURSDAY = auto()
    FRIDAY = auto()
    SATURDAY = auto()
    SUNDAY = auto()


def is_leap(year: int) -> bool:
    return (year % 4 == 0 and year % 100 != 0) or year % 400 == 0


def day_of_week(date: str) -> Weekday:
    if len(date) != 10:
        raise ValueError("bad format")
    for i, c in enumerate(date):
        if i in (4, 7):
            if c != "-":
                raise ValueError("bad format")
        elif not ("0" <= c <= "9"):
            raise ValueError("bad format")
    y, m, d = int(date[0:4]), int(date[5:7]), int(date[8:10])
    if y < 1583:
        raise ValueError("bad year")
    if m < 1 or m > 12:
        raise ValueError("bad month")
    mdays = [31, 29 if is_leap(y) else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    if d < 1 or d > mdays[m - 1]:
        raise ValueError("bad day")
    days = 0
    for yy in range(1583, y):
        days += 366 if is_leap(yy) else 365
    days += sum(mdays[: m - 1]) + d - 1
    # 1583-01-01 was a Saturday (index 5 with Monday = 0)
    return list(Weekday)[(5 + days) % 7]
