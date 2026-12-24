import hashlib
import os
import re
import sys
import urllib.error
import urllib.request


def get(url):
    try:
        with urllib.request.urlopen(url, timeout=10) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()
    except OSError:
        return None, b""


def main(base, name, outdir):
    base = base.rstrip("/")
    st, sums = get(f"{base}/files/{name}.sha256")
    if st != 200:
        print(f"download failed: {st}", file=sys.stderr)
        return 1
    st, data = get(f"{base}/files/{name}")
    if st != 200:
        print(f"download failed: {st}", file=sys.stderr)
        return 1
    want = sums[:64].decode("ascii", "replace")
    if not re.fullmatch(r"[0-9A-Fa-f]{64}", want) or hashlib.sha256(data).hexdigest() != want.lower():
        print("checksum mismatch", file=sys.stderr)
        return 1
    os.makedirs(outdir, exist_ok=True)
    tmp = os.path.join(outdir, "." + name + ".part")
    with open(tmp, "wb") as f:
        f.write(data)
    os.replace(tmp, os.path.join(outdir, name))
    print(f"saved {outdir}/{name} ({len(data)} bytes)")
    return 0


sys.exit(main(*sys.argv[1:4]))
