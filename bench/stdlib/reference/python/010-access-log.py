import datetime
import re
import sys

LINE = re.compile(r'^(\S+) (\S+) (\S+) \[([0-9]{2})/(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)/([0-9]{4}):'
                  r'([0-9]{2}):([0-9]{2}):([0-9]{2}) ([+-][0-9]{4})\] "(\S+) (\S+) (\S+)" ([0-9]{3}) ([0-9]+|-) '
                  r'([0-9]+(\.[0-9]{1,3})?)$')
MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]


def f3(ms):
    return f"{ms // 1000}.{ms % 1000:03d}"


def main(path):
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    rows, bad = [], 0
    for line in text.split("\n"):
        if line == "":
            continue
        m = LINE.match(line)
        if not m:
            bad += 1
            continue
        g = m.groups()
        off = int(g[9][1:3]) * 60 + int(g[9][3:5])
        off = off if g[9][0] == "+" else -off
        t = datetime.datetime(int(g[5]), MONTHS.index(g[4]) + 1, int(g[3]), int(g[6]), int(g[7]), int(g[8]))
        t -= datetime.timedelta(minutes=off)
        whole, _, frac = g[15].partition(".")
        rows.append((g[10], g[11].split("?")[0], int(g[13]), int(whole) * 1000 + int((frac + "000")[:3]),
                     t.strftime("%Y-%m-%d %H")))
    if not rows:
        print(f"requests: 0\nmalformed: {bad}")
        return 0
    st, paths, hours = {}, {}, {}
    for meth, p, s, ms, h in rows:
        st[s] = st.get(s, 0) + 1
        paths[p] = paths.get(p, 0) + 1
        hours[h] = hours.get(h, 0) + 1
    top = sorted(paths.items(), key=lambda kv: (-kv[1], kv[0].encode()))[:3]
    slow = rows[0]
    for r in rows:
        if r[3] > slow[3]:
            slow = r
    times = sorted(r[3] for r in rows)
    k = (95 * len(times) + 99) // 100
    busy = sorted(hours.items(), key=lambda kv: (-kv[1], kv[0]))[0]
    print(f"requests: {len(rows)}")
    print("status: " + " ".join(f"{c}={st[c]}" for c in sorted(st)))
    print("top paths: " + ", ".join(f"{p} ({c})" for p, c in top))
    print(f"slowest: {slow[0]} {slow[1]} {f3(slow[3])}")
    print(f"p95: {f3(times[k - 1])}")
    print(f"busiest hour: {busy[0]}:00 UTC ({busy[1]})")
    print(f"malformed: {bad}")
    return 0


sys.exit(main(sys.argv[1]))
