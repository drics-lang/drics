import os


def eval_rule(flag: str, rule: str, user: str, groups: list[str]) -> bool:
    res = True
    gs = set(groups)
    for clause in rule.split(";"):
        neg = clause.startswith("!")
        body = clause[1:] if neg else clause
        if body == "":
            raise ValueError("empty clause")
        if body == "on":
            v = True
        elif body == "off":
            v = False
        elif body.startswith("users:") or body.startswith("groups:"):
            kind, _, rest = body.partition(":")
            names = rest.split("|")
            if any(n == "" for n in names):
                raise ValueError(f"empty name in {kind}")
            v = user in names if kind == "users" else any(n in gs for n in names)
        elif body.startswith("percent:"):
            n = body[len("percent:"):]
            if not (1 <= len(n) <= 3 and all("0" <= c <= "9" for c in n)) or int(n) > 100:
                raise ValueError(f"bad percent {n}")
            h = 0
            for c in flag + ":" + user:
                h = (h * 31 + ord(c)) % 1000003
            v = h % 100 < int(n)
        else:
            raise ValueError(f"unknown clause {body}")
        if neg:
            v = not v
        res = res and v
    return res


def enabled_flags(flags: list[str], user: str, groups: list[str]) -> list[str]:
    out = []
    for f in flags:
        if f in out:
            continue
        rule = os.environ.get("DRICSBENCH_FLAG_" + f.upper())
        if rule is None:
            continue
        try:
            on = eval_rule(f, rule, user, groups)
        except ValueError as e:
            raise ValueError(f"{f}: {e}")
        if on:
            out.append(f)
    return out
