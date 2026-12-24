def strip_comments(src: str) -> str:
    out = []
    i, n, line = 0, len(src), 1
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = n if j < 0 else j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2)
            if j < 0:
                raise ValueError("unterminated comment")
            line += src.count("\n", i, j)
            out.append(" ")
            i = j + 2
        elif c in "\"'":
            start_line = line
            j = i + 1
            while True:
                if j >= n or src[j] == "\n":
                    raise ValueError(f"unterminated string on line {start_line}")
                if src[j] == "\\":
                    j += 1
                    if j >= n or src[j] == "\n":
                        continue
                    j += 1
                    continue
                if src[j] == c:
                    break
                j += 1
            out.append(src[i:j + 1])
            i = j + 1
        else:
            if c == "\n":
                line += 1
            out.append(c)
            i += 1
    return "".join(out)
