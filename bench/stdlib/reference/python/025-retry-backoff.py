import sys
import time
import urllib.error
import urllib.request

DELAYS = [0.1, 0.2, 0.4, 0.8]


def main(url):
    for n in range(1, 6):
        req = urllib.request.Request(url, headers={"x-attempt": str(n)})
        retry_after = None
        try:
            with urllib.request.urlopen(req, timeout=2) as r:
                status, body = r.status, r.read()
        except urllib.error.HTTPError as e:
            status, body = e.code, e.read()
            ra = e.headers.get("retry-after")
            if ra and ra.strip().isdigit():
                retry_after = int(ra.strip())
        except OSError:
            status, body = None, b""
        print(f"attempt {n}: {status if status is not None else 'error'}", flush=True)
        if status is not None and 200 <= status <= 299:
            sys.stdout.write(body.decode("utf-8", "replace"))
            if not body.endswith(b"\n"):
                print()
            return 0
        if status is not None and status not in (429, 500, 502, 503, 504):
            print(f"failed: {status}")
            return 1
        if n < 5:
            time.sleep(retry_after if status == 429 and retry_after is not None else DELAYS[n - 1])
    print("gave up after 5 attempts")
    return 1


sys.exit(main(sys.argv[1]))
