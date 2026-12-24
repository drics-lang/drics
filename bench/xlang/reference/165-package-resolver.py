from dataclasses import dataclass


@dataclass
class Release:
    name: str
    version: str
    deps: list[str]


def _ver(v):
    parts = v.split(".")
    if len(parts) != 3 or not all(1 <= len(p) <= 6 and all("0" <= c <= "9" for c in p) for p in parts):
        raise ValueError(f"bad version {v}")
    return tuple(int(p) for p in parts)


def satisfies(version: str, constraint: str) -> bool:
    v = _ver(version)
    if constraint == "*":
        return True
    ok = True
    for comp in constraint.split(","):
        for op in (">=", "<=", ">", "<", "=", "^"):
            if comp.startswith(op):
                break
        else:
            raise ValueError(f"bad constraint {constraint}")
        w = _ver(comp[len(op):])
        if op == ">=":
            h = v >= w
        elif op == "<=":
            h = v <= w
        elif op == ">":
            h = v > w
        elif op == "<":
            h = v < w
        elif op == "=":
            h = v == w
        else:
            a, b, c = w
            up = (a + 1, 0, 0) if a > 0 else ((0, b + 1, 0) if b > 0 else (0, 0, c + 1))
            h = w <= v < up
        ok = ok and h
    return ok


def resolve(releases: list[Release], root: list[str]) -> list[str]:
    by_name: dict[str, list[Release]] = {}
    for r in releases:
        by_name.setdefault(r.name, []).append(r)
    chosen: dict[str, tuple[Release, str]] = {}
    queue = [(r, "root") for r in root]
    i = 0
    while i < len(queue):
        req, who = queue[i]
        i += 1
        parts = req.split(" ")
        if len(parts) != 2 or parts[0] == "":
            raise ValueError(f"bad requirement {req}")
        name, cons = parts
        if name in chosen:
            rel, by = chosen[name]
            if not satisfies(rel.version, cons):
                raise ValueError(f"conflict: {name}@{rel.version} chosen by {by} does not satisfy {cons} from {who}")
            continue
        if name not in by_name:
            raise ValueError(f"unknown package {name} from {who}")
        best = None
        for r in by_name[name]:
            if satisfies(r.version, cons) and (best is None or _ver(r.version) > _ver(best.version)):
                best = r
        if best is None:
            raise ValueError(f"no version of {name} satisfies {cons} from {who}")
        chosen[name] = (best, who)
        for d in best.deps:
            queue.append((d, f"{name}@{best.version}"))
    return [f"{n}@{chosen[n][0].version}" for n in sorted(chosen)]
