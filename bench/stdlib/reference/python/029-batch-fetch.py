import concurrent.futures
import hashlib
import http.client
import sys
import urllib.parse


def fetch(url):
    u = urllib.parse.urlsplit(url)
    conn = http.client.HTTPConnection(u.hostname, u.port or 80, timeout=2)
    try:
        conn.request("GET", (u.path or "/") + ("?" + u.query if u.query else ""))
        r = conn.getresponse()
        body = r.read()
        return f"{r.status} {len(body)} {hashlib.sha256(body).hexdigest()[:12]} {url}", 200 <= r.status <= 299
    except (OSError, http.client.HTTPException):
        return f"ERR - - {url}", False
    finally:
        conn.close()


def main(path):
    try:
        with open(path, encoding="utf-8") as f:
            urls = [l.strip() for l in f.read().split("\n") if l.strip()]
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        res = list(pool.map(fetch, urls))
    for line, _ in res:
        print(line)
    ok = sum(1 for _, good in res if good)
    print(f"ok: {ok}, failed: {len(res) - ok}")
    return 0


sys.exit(main(sys.argv[1]))
