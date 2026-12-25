import time

NAMES = ["minute", "hour", "day", "month", "weekday"]
RANGES = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 6)]


def _num(s):
    if not 1 <= len(s) <= 2 or not all("0" <= c <= "9" for c in s):
        raise KeyError
    return int(s)


def _field(text, lo, hi):
    out = set()
    for item in text.split(","):
        rng, slash, step = item.partition("/")
        st = 1
        if slash:
            st = _num(step)
            if st == 0:
                raise KeyError
        if rng == "*":
            a, b = lo, hi
        elif "-" in rng:
            x, _, y = rng.partition("-")
            a, b = _num(x), _num(y)
        else:
            a = _num(rng)
            b = hi if slash else a
        if a < lo or b > hi or a > b:
            raise KeyError
        out.update(range(a, b + 1, st))
    return out


def _parse(expr):
    fs = [w for w in expr.split(" ") if w != ""]
    if len(fs) != 5:
        raise ValueError("expected 5 fields")
    sets = []
    for k, f in enumerate(fs):
        try:
            sets.append(_field(f, *RANGES[k]))
        except KeyError:
            raise ValueError(f"bad {NAMES[k]} field")
    return sets


def _days_from_civil(y, m, d):
    y -= m <= 2
    era = y // 400
    yoe = y - era * 400
    doy = (153 * (m + (-3 if m > 2 else 9)) + 2) // 5 + d - 1
    doe = yoe * 365 + yoe // 4 - yoe // 100 + doy
    return era * 146097 + doe - 719468


def _civil_from_days(z):
    z += 719468
    era = z // 146097
    doe = z - era * 146097
    yoe = (doe - doe // 1460 + doe // 36524 - doe // 146096) // 365
    y = yoe + era * 400
    doy = doe - (365 * yoe + yoe // 4 - yoe // 100)
    mp = (5 * doy + 2) // 153
    d = doy - (153 * mp + 2) // 5 + 1
    m = mp + 3 if mp < 10 else mp - 9
    return (y + (m <= 2), m, d)


def _month_len(y, m):
    if m == 2:
        return 29 if (y % 4 == 0 and y % 100 != 0) or y % 400 == 0 else 28
    return 30 if m in (4, 6, 9, 11) else 31


def _parse_time(s):
    ok = len(s) == 16 and s[4] == "-" and s[7] == "-" and s[10] == " " and s[13] == ":"
    digits = s[0:4] + s[5:7] + s[8:10] + s[11:13] + s[14:16] if ok else ""
    if not ok or not all("0" <= c <= "9" for c in digits):
        raise ValueError("bad time")
    y, mo, d, h, mi = int(s[0:4]), int(s[5:7]), int(s[8:10]), int(s[11:13]), int(s[14:16])
    if not (1970 <= y <= 9990 and 1 <= mo <= 12 and 1 <= d <= _month_len(y, mo) and h <= 23 and mi <= 59):
        raise ValueError("bad time")
    return y, mo, d, h, mi


def cron_next(expr: str, after: str) -> str:
    mins, hours, days, months, wdays = _parse(expr)
    y, mo, d, h, mi = _parse_time(after)
    day0 = _days_from_civil(y, mo, d)
    for k in range(0, 2923):
        z = day0 + k
        yy, mm, dd = _civil_from_days(z)
        wd = (z + 4) % 7
        if dd not in days or mm not in months or wd not in wdays:
            continue
        for hh in sorted(hours):
            for mn in sorted(mins):
                if k == 0 and (hh, mn) <= (h, mi):
                    continue
                return f"{yy:04d}-{mm:02d}-{dd:02d} {hh:02d}:{mn:02d}"
    raise ValueError("no match")


def cron_due_now(expr: str) -> bool:
    mins, hours, days, months, wdays = _parse(expr)
    now = time.time_ns() // 1_000_000
    z = now // 86400000
    rest = now % 86400000
    yy, mm, dd = _civil_from_days(z)
    return (rest // 60000 % 60 in mins and rest // 3600000 in hours and dd in days and mm in months
            and (z + 4) % 7 in wdays)
