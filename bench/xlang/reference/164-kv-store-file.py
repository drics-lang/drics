def _is_int(s):
    t = s[1:] if s.startswith("-") else s
    return 1 <= len(t) <= 12 and all("0" <= c <= "9" for c in t)


def apply_commands(lines: list[str]) -> dict[str, str]:
    store: dict[str, str] = {}
    saved = []  # one dict per open transaction: key -> previous value (None = absent)

    def change(k, v):
        if saved and k not in saved[-1]:
            saved[-1][k] = store.get(k)
        if v is None:
            store.pop(k, None)
        else:
            store[k] = v

    for ln_no, line in enumerate(lines, 1):
        if line == "" or line.startswith("#"):
            continue
        bad = ValueError(f"line {ln_no}: bad command")
        if line == "begin":
            saved.append({})
            continue
        if line in ("commit", "rollback"):
            if not saved:
                raise ValueError(f"line {ln_no}: no transaction")
            top = saved.pop()
            if line == "rollback":
                for k, v in top.items():
                    if v is None:
                        store.pop(k, None)
                    else:
                        store[k] = v
            elif saved:
                for k, v in top.items():
                    if k not in saved[-1]:
                        saved[-1][k] = v
            continue
        cmd, sp, rest = line.partition(" ")
        if cmd == "set":
            k, sp2, v = rest.partition(" ")
            if not sp or not sp2 or k == "":
                raise bad
            change(k, v)
        elif cmd == "del":
            if not sp or rest == "" or " " in rest:
                raise bad
            change(rest, None)
        elif cmd == "incr":
            k, sp2, n = rest.partition(" ")
            if not sp or not sp2 or k == "" or not _is_int(n):
                raise bad
            cur = store.get(k, "0")
            if not _is_int(cur):
                raise ValueError(f"line {ln_no}: not an integer: {k}")
            change(k, str(int(cur) + int(n)))
        else:
            raise bad
    if saved:
        raise ValueError("unclosed transaction")
    return store


def replay(commands_path: str, snapshot_path: str) -> str:
    try:
        with open(commands_path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError:
        raise ValueError(f"cannot read {commands_path}")
    lines = text.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    store = apply_commands(lines)
    snap = "".join(f"{k}={store[k]}\n" for k in sorted(store))
    try:
        with open(snapshot_path, "w", encoding="utf-8", newline="") as f:
            f.write(snap)
    except OSError:
        raise ValueError(f"cannot write {snapshot_path}")
    try:
        with open(snapshot_path, encoding="utf-8", newline="") as f:
            return f.read()
    except OSError:
        raise ValueError(f"cannot read {snapshot_path}")
