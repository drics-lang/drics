import os
import stat
import sys


def main(argv):
    root = argv[0]
    ext = argv[2] if len(argv) == 3 and argv[1] == "--ext" else None
    if not os.path.isdir(root):
        print(f"not a directory: {root}", file=sys.stderr)
        return 1
    found = []

    def walk(d, rel):
        try:
            names = os.listdir(d)
        except OSError as e:
            if not rel:
                raise
            return
        for n in names:
            if n.startswith("."):
                continue
            p = os.path.join(d, n)
            st = os.lstat(p)
            r = rel + "/" + n if rel else n
            if stat.S_ISLNK(st.st_mode):
                continue
            if stat.S_ISDIR(st.st_mode):
                walk(p, r)
            elif stat.S_ISREG(st.st_mode) and (ext is None or n.endswith(ext)):
                found.append((r, st.st_size))
    try:
        walk(root, "")
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    found.sort(key=lambda x: x[0].encode())
    for r, s in found:
        print(f"{r}\t{s}")
    print(f"total: {len(found)} files, {sum(s for _, s in found)} bytes")
    return 0


sys.exit(main(sys.argv[1:]))
