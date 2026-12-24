import hashlib
import re
import sys


def digest(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def main(argv):
    if len(argv) >= 2 and argv[0] == "sum":
        code = 0
        for name in argv[1:]:
            try:
                print(f"{digest(name)}  {name}")
            except OSError:
                print(f"checksum: {name}: cannot read", file=sys.stderr)
                code = 1
        return code
    if len(argv) == 2 and argv[0] == "check":
        try:
            with open(argv[1], encoding="utf-8") as f:
                lines = f.read().split("\n")
        except OSError as e:
            print(e, file=sys.stderr)
            return 1
        counts = {"OK": 0, "FAILED": 0, "MISSING": 0, "malformed": 0}
        for n, line in enumerate(lines, 1):
            if line.endswith("\r"):
                line = line[:-1]
            if line == "":
                continue
            m = re.fullmatch(r"([0-9A-Fa-f]{64})  (.+)", line)
            if not m:
                print(f"line {n}: malformed")
                counts["malformed"] += 1
                continue
            try:
                ok = digest(m.group(2)) == m.group(1).lower()
                res = "OK" if ok else "FAILED"
            except OSError:
                res = "MISSING"
            counts[res] += 1
            print(f"{m.group(2)}: {res}")
        print(f"summary: {counts['OK']} OK, {counts['FAILED']} FAILED, {counts['MISSING']} MISSING, {counts['malformed']} malformed")
        return 0 if counts["OK"] == sum(counts.values()) else 1
    print("usage: PROG sum FILE... | PROG check SUMS", file=sys.stderr)
    return 1


sys.exit(main(sys.argv[1:]))
