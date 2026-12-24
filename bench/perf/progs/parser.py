def parse_field(s):
    n = 0
    if len(s) == 0:
        return ("err", "empty")
    for c in s:
        if c < "0" or c > "9":
            return ("err", "bad digit " + c)
        n = n * 10 + (ord(c) - 48)
    return ("ok", n)


def parse_line(line):
    total = 0
    for f in line.split(" "):
        r = parse_field(f)
        if r[0] == "err":
            return r
        total += r[1]
    return ("ok", total)


def main():
    lines = []
    i = 0
    while i < 1000:
        if i % 10 == 0:
            lines.append(str(i) + " 12 x" + str(i))
        else:
            lines.append(str(i) + " 345 6789 " + str(i * 7))
        i += 1
    good = 0
    bad = 0
    total = 0
    for r in range(100):
        for line in lines:
            res = parse_line(line)
            if res[0] == "ok":
                good += 1
                total += res[1]
            else:
                bad += 1
    print(good, bad, total)


main()
