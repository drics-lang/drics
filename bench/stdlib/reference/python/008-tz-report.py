import datetime
import json
import sys
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError


def main(path):
    try:
        with open(path, encoding="utf-8") as f:
            doc = json.load(f)
    except (OSError, ValueError) as e:
        print(e, file=sys.stderr)
        return 1
    zones = {}
    for z in doc["zones"]:
        try:
            zones[z] = ZoneInfo(z)
        except (ZoneInfoNotFoundError, ValueError):
            print(f"unknown time zone: {z}", file=sys.stderr)
            return 1
    out = []
    for m in doc["meetings"]:
        out.append(m["title"])
        s = datetime.datetime.fromisoformat(m["start"].replace("Z", "+00:00"))
        e = s + datetime.timedelta(minutes=m["minutes"])
        for z in doc["zones"]:
            ls, le = s.astimezone(zones[z]), e.astimezone(zones[z])
            mins = int(ls.utcoffset().total_seconds() // 60)
            sign = "+" if mins >= 0 else "-"
            mins = abs(mins)
            days = (le.date() - ls.date()).days
            extra = f" +{days}d" if days else ""
            out.append(f"  {z}: {ls:%Y-%m-%d %H:%M}-{le:%H:%M}{extra} (UTC{sign}{mins // 60:02d}:{mins % 60:02d})")
    print("\n".join(out))
    return 0


sys.exit(main(sys.argv[1]))
