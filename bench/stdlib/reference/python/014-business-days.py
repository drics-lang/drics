import datetime
import re
import sys

WD = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]


def date(s):
    if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", s):
        raise ValueError(f"bad date: {s}")
    return datetime.date.fromisoformat(s)


def main(argv):
    try:
        a, b = date(argv[0]), date(argv[1])
    except (ValueError, IndexError) as e:
        print(e, file=sys.stderr)
        return 1
    if a > b:
        print("FROM is after TO", file=sys.stderr)
        return 1
    try:
        with open(argv[2], encoding="utf-8") as f:
            lines = f.read().split("\n")
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    hol = set()
    for n, line in enumerate(lines, 1):
        if line.strip() == "" or line.startswith("#"):
            continue
        try:
            if len(line) > 10 and line[10] != " ":
                raise ValueError
            hol.add(date(line[:10]))
        except ValueError:
            print(f"line {n}: bad holiday", file=sys.stderr)
            return 1
    months, d = {}, a
    while d <= b:
        k = f"{d.year:04d}-{d.month:02d}"
        months.setdefault(k, 0)
        if d.weekday() < 5 and d not in hol:
            months[k] += 1
        d += datetime.timedelta(days=1)
    n = b + datetime.timedelta(days=1)
    while n.weekday() >= 5 or n in hol:
        n += datetime.timedelta(days=1)
    for k, v in months.items():
        print(f"{k}: {v}")
    print(f"total: {sum(months.values())}")
    print(f"next: {n.isoformat()} {WD[n.weekday()]}")
    return 0


sys.exit(main(sys.argv[1:]))
