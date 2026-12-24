import hashlib
import os
import stat
import sys


def main(root):
    if not os.path.isdir(root):
        print(f"not a directory: {root}", file=sys.stderr)
        return 1
    groups = {}

    def walk(d, rel):
        for n in os.listdir(d):
            p = os.path.join(d, n)
            r = rel + "/" + n if rel else n
            st = os.lstat(p)
            if stat.S_ISDIR(st.st_mode):
                walk(p, r)
            elif stat.S_ISREG(st.st_mode) and st.st_size > 0:
                with open(p, "rb") as f:
                    data = f.read()
                groups.setdefault(hashlib.sha256(data).hexdigest(), [len(data), []])[1].append(r)
    try:
        walk(root, "")
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    gs = [(h, size, sorted(ps, key=lambda p: p.encode())) for h, (size, ps) in groups.items() if len(ps) > 1]
    gs.sort(key=lambda g: g[2][0].encode())
    wasted = 0
    for h, size, ps in gs:
        print(f"{h[:12]} {size}: {', '.join(ps)}")
        wasted += size * (len(ps) - 1)
    print(f"groups: {len(gs)}, wasted: {wasted} bytes")
    return 0


sys.exit(main(sys.argv[1]))
