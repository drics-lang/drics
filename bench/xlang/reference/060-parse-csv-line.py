def parse_csv_line(line: str) -> list[str]:
    fields = []
    i, n = 0, len(line)
    while True:
        if i < n and line[i] == '"':
            i += 1
            buf = []
            while True:
                if i >= n:
                    raise ValueError("unterminated quote")
                if line[i] == '"':
                    if i + 1 < n and line[i + 1] == '"':
                        buf.append('"')
                        i += 2
                    else:
                        i += 1
                        break
                else:
                    buf.append(line[i])
                    i += 1
            if i < n and line[i] != ",":
                raise ValueError(f"expected comma at {i}")
            fields.append("".join(buf))
        else:
            start = i
            while i < n and line[i] != ",":
                if line[i] == '"':
                    raise ValueError(f"quote in unquoted field at {i}")
                i += 1
            fields.append(line[start:i])
        if i >= n:
            return fields
        i += 1  # skip the comma
