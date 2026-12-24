import json
import sys
import urllib.error
import urllib.parse
import urllib.request


def get(url):
    try:
        with urllib.request.urlopen(url, timeout=10) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def main(base):
    seen = {}
    pages, cursor = 0, None
    while True:
        q = [("limit", "50")] + ([("cursor", cursor)] if cursor is not None else [])
        try:
            status, body = get(base.rstrip("/") + "/items?" + urllib.parse.urlencode(q))
        except OSError as e:
            print(f"no answer: {e}", file=sys.stderr)
            return 1
        if status != 200:
            print(f"status {status}", file=sys.stderr)
            return 1
        page = json.loads(body)
        pages += 1
        for it in page["items"]:
            seen.setdefault(it["id"], it["value"])
        cursor = page.get("next_cursor")
        if cursor is None:
            break
    print(f"pages: {pages}")
    print(f"items: {len(seen)}")
    print(f"sum: {sum(seen.values())}")
    if seen:
        i, v = sorted(seen.items(), key=lambda kv: (-kv[1], kv[0]))[0]
        print(f"max: id {i} (value {v})")
    return 0


sys.exit(main(sys.argv[1]))
