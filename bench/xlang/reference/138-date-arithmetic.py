from dataclasses import dataclass


@dataclass
class Date:
    year: int
    month: int
    day: int


def _leap(y):
    return y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)


def _mdays(y, m):
    if m == 2:
        return 29 if _leap(y) else 28
    return 30 if m in (4, 6, 9, 11) else 31


def parse_date(s: str) -> Date:
    ok = len(s) == 10 and s[4] == "-" and s[7] == "-" and all("0" <= s[k] <= "9" for k in (0, 1, 2, 3, 5, 6, 8, 9))
    if not ok:
        raise ValueError(f"bad format: {s}")
    y, m, d = int(s[0:4]), int(s[5:7]), int(s[8:10])
    if y == 0:
        raise ValueError(f"bad year: {s}")
    if not 1 <= m <= 12:
        raise ValueError(f"bad month: {s}")
    if not 1 <= d <= _mdays(y, m):
        raise ValueError(f"bad day: {s}")
    return Date(y, m, d)


def _to_days(d):
    # days since 0001-01-01 (that day is 0)
    y = d.year - 1
    n = y * 365 + y // 4 - y // 100 + y // 400
    for m in range(1, d.month):
        n += _mdays(d.year, m)
    return n + d.day - 1


def _from_days(n):
    # inverse of _to_days for 0 <= n
    y400, n = divmod(n, 146097)
    year = y400 * 400 + 1
    while True:
        ylen = 366 if _leap(year) else 365
        if n < ylen:
            break
        n -= ylen
        year += 1
    m = 1
    while n >= _mdays(year, m):
        n -= _mdays(year, m)
        m += 1
    return Date(year, m, n + 1)


def _in_range(n):
    return 0 <= n <= _to_days(Date(9999, 12, 31))


def add_days(d: Date, n: int) -> Date:
    t = _to_days(d) + n
    if not _in_range(t):
        raise ValueError("out of range")
    return _from_days(t)


def add_months(d: Date, n: int) -> Date:
    idx = d.year * 12 + (d.month - 1) + n
    y, m = divmod(idx, 12)
    m += 1
    if not 1 <= y <= 9999:
        raise ValueError("out of range")
    return Date(y, m, min(d.day, _mdays(y, m)))


def days_between(a: Date, b: Date) -> int:
    return _to_days(b) - _to_days(a)


def _fmt(d):
    return f"{d.year:04d}-{d.month:02d}-{d.day:02d}"


UNITS = {"day": "d", "days": "d", "week": "w", "weeks": "w", "month": "m", "months": "m", "year": "y", "years": "y"}


def date_calc(expr: str) -> str:
    words = [w for w in expr.split(" ") if w != ""]
    if not words:
        raise ValueError("syntax error")
    cur = parse_date(words[0])
    pos = 1
    while pos < len(words):
        op = words[pos]
        if op not in ("+", "-") or pos + 1 >= len(words):
            raise ValueError("syntax error")
        w = words[pos + 1]
        if w != "" and all("0" <= c <= "9" for c in w):
            if len(w) > 7 or pos + 2 >= len(words):
                raise ValueError("syntax error")
            unit = words[pos + 2]
            if unit not in UNITS:
                raise ValueError(f"bad unit {unit}")
            n = int(w) * (1 if op == "+" else -1)
            kind = UNITS[unit]
            if kind == "d":
                cur = add_days(cur, n)
            elif kind == "w":
                cur = add_days(cur, 7 * n)
            elif kind == "m":
                cur = add_months(cur, n)
            else:
                cur = add_months(cur, 12 * n)
            pos += 3
        else:
            if op != "-":
                raise ValueError("syntax error")
            other = parse_date(w)
            if pos + 2 != len(words):
                raise ValueError("syntax error")
            return f"{days_between(other, cur)} days"
    return _fmt(cur)
