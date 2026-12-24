import csv
import hashlib
import io
import json
import os
import sys
import urllib.error
import urllib.request


def main(base, path):
    token = os.environ.get("API_TOKEN")
    if not token:
        print("API_TOKEN is not set", file=sys.stderr)
        return 1
    try:
        with open(path, encoding="utf-8", newline="") as f:
            rows = list(csv.reader(io.StringIO(f.read())))
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    c = {"created": 0, "existing": 0, "rejected": 0, "failed": 0}
    for name, email, plan in [r for r in rows[1:] if r]:
        body = json.dumps({"name": name, "email": email, "plan": plan}).encode()
        req = urllib.request.Request(base.rstrip("/") + "/users", data=body, method="POST", headers={
            "content-type": "application/json", "authorization": "Bearer " + token,
            "idempotency-key": hashlib.sha256(email.lower().encode()).hexdigest()})
        try:
            with urllib.request.urlopen(req, timeout=10) as r:
                status, data = r.status, r.read()
        except urllib.error.HTTPError as e:
            status, data = e.code, e.read()
        except OSError:
            status, data = None, b""
        if status == 201:
            print(f"created {email} id={json.loads(data)['id']}")
            c["created"] += 1
        elif status == 409:
            print(f"exists {email} id={json.loads(data)['id']}")
            c["existing"] += 1
        elif status == 422:
            print(f"rejected {email}: {json.loads(data)['error']}")
            c["rejected"] += 1
        else:
            print(f"failed {email}: {status if status is not None else 'error'}")
            c["failed"] += 1
            break
    print(f"created {c['created']}, existing {c['existing']}, rejected {c['rejected']}, failed {c['failed']}")
    return 0 if c["rejected"] == 0 and c["failed"] == 0 else 1


sys.exit(main(sys.argv[1], sys.argv[2]))
