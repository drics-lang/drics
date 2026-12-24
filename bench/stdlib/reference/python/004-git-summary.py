import datetime
import re
import sys


def main(argv):
    since = None
    if len(argv) == 3 and argv[1] == "--since":
        try:
            if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", argv[2]):
                raise ValueError
            since = datetime.date.fromisoformat(argv[2])
        except ValueError:
            print("bad date", file=sys.stderr)
            return 1
    elif len(argv) != 1:
        print("usage: PROG LOG [--since DATE]", file=sys.stderr)
        return 1
    try:
        with open(argv[0], encoding="utf-8") as f:
            text = f.read()
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    commits = []
    cur = None
    for line in text.split("\n"):
        if re.match(r"commit [0-9a-f]{40}( |$)", line):
            cur = {"author": None, "date": None, "files": []}
            commits.append(cur)
        elif cur is None or line.startswith(" ") or line == "":
            continue
        elif line.startswith("Author:"):
            cur["author"] = line[len("Author:"):].strip()
        elif line.startswith("Date:"):
            cur["date"] = datetime.datetime.fromisoformat(line[5:].strip().replace("Z", "+00:00")).astimezone(datetime.timezone.utc)
        else:
            m = re.fullmatch(r"([0-9]+|-)\t([0-9]+|-)\t(.+)", line)
            if m:
                a = 0 if m.group(1) == "-" else int(m.group(1))
                d = 0 if m.group(2) == "-" else int(m.group(2))
                cur["files"].append((a, d, m.group(3)))
    if since:
        commits = [c for c in commits if c["date"].date() >= since]
    print(f"commits: {len(commits)}")
    if not commits:
        return 0
    authors, files = {}, {}
    for c in commits:
        a = authors.setdefault(c["author"], [0, 0, 0])
        a[0] += 1
        for ad, de, p in c["files"]:
            a[1] += ad
            a[2] += de
        for p in {p for _, _, p in c["files"]}:
            files[p] = files.get(p, 0) + 1
    print(f"authors: {len(authors)}")
    for name, (n, ad, de) in sorted(authors.items(), key=lambda kv: (-kv[1][0], kv[0].encode())):
        print(f"{name}: {n} commits, +{ad} -{de}")
    if files:
        top = sorted(files.items(), key=lambda kv: (-kv[1], kv[0].encode()))[:3]
        print("top files: " + ", ".join(f"{p} ({n})" for p, n in top))
    dates = [c["date"].date() for c in commits]
    print(f"range: {min(dates)} .. {max(dates)}")
    return 0


sys.exit(main(sys.argv[1:]))
