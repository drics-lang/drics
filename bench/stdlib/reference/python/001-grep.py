import sys


def main(argv):
    opts = set()
    i = 0
    while i < len(argv) and argv[i] in ("-i", "-n", "-v", "-c"):
        opts.add(argv[i])
        i += 1
    if i < len(argv) and argv[i].startswith("-") and len(argv[i]) > 1:
        print(f"grep: unknown option {argv[i]}", file=sys.stderr)
        return 2
    rest = argv[i:]
    if len(rest) < 2:
        print("usage: grep [-i] [-n] [-v] [-c] PATTERN FILE...", file=sys.stderr)
        return 2
    pattern, files = rest[0], rest[1:]

    def fold(s):
        return "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in s) if "-i" in opts else s
    pat = fold(pattern)
    multi = len(files) > 1
    out, selected, bad = [], 0, False
    for name in files:
        try:
            with open(name, "rb") as f:
                text = f.read().decode("utf-8", "replace")
        except OSError:
            print(f"grep: {name}: cannot read", file=sys.stderr)
            bad = True
            continue
        lines = text.split("\n")
        if text.endswith("\n"):
            lines.pop()
        if text == "":
            lines = []
        count = 0
        for n, line in enumerate(lines, 1):
            hit = pat in fold(line)
            if hit != ("-v" in opts):
                count += 1
                if "-c" not in opts:
                    prefix = (name + ":" if multi else "") + (f"{n}:" if "-n" in opts else "")
                    out.append(prefix + line)
        if "-c" in opts:
            out.append((name + ":" if multi else "") + str(count))
        selected += count
    sys.stdout.write("".join(l + "\n" for l in out))
    return 2 if bad else (0 if selected else 1)


sys.exit(main(sys.argv[1:]))
