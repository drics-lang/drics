import datetime
import json
import sys


def main(path):
    try:
        with open(path, encoding="utf-8") as f:
            orders = json.load(f)
        if not isinstance(orders, list):
            raise ValueError("not an array")
    except (OSError, ValueError) as e:
        print(e, file=sys.stderr)
        return 1
    if not orders:
        print(json.dumps({"orders": 0, "by_status": {}, "revenue_cents": 0, "top_customers": [], "skus": [],
                          "first": None, "last": None, "busiest_day": None}))
        return 0
    by, spent, names, skus, days, times = {}, {}, {}, set(), {}, []
    rev = 0
    for o in orders:
        by[o["status"]] = by.get(o["status"], 0) + 1
        cid = o["customer"]["id"]
        names.setdefault(cid, o["customer"]["name"])
        total = 0
        for i in o["items"]:
            skus.add(i["sku"])
            total += i["qty"] * i["price_cents"]
        if o["status"] == "paid":
            rev += total
            spent[cid] = spent.get(cid, 0) + total
        t = datetime.datetime.fromisoformat(o["created"].replace("Z", "+00:00")).astimezone(datetime.timezone.utc)
        times.append(t)
        d = t.date().isoformat()
        days[d] = days.get(d, 0) + 1
    top = sorted(spent.items(), key=lambda kv: (-kv[1], kv[0].encode()))[:3]
    fmt = "%Y-%m-%dT%H:%M:%SZ"
    print(json.dumps({"orders": len(orders), "by_status": by, "revenue_cents": rev,
                      "top_customers": [{"id": c, "name": names[c], "spent_cents": s} for c, s in top],
                      "skus": sorted(skus, key=lambda s: s.encode()), "first": min(times).strftime(fmt),
                      "last": max(times).strftime(fmt), "busiest_day": sorted(days.items(), key=lambda kv: (-kv[1], kv[0]))[0][0]}))
    return 0


sys.exit(main(sys.argv[1]))
