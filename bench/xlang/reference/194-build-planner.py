from dataclasses import dataclass


@dataclass
class Rule:
    target: str
    deps: list[str]


def parse_rules(text: str) -> list[Rule]:
    rules = []
    seen = set()
    for n, raw in enumerate(text.split("\n"), 1):
        line = raw.strip(" ")
        if line == "" or line.startswith("#"):
            continue
        if ":" not in line:
            raise ValueError(f"line {n}: missing colon")
        t, _, rest = line.partition(":")
        t = t.strip(" ")
        if t == "" or " " in t:
            raise ValueError(f"line {n}: bad target")
        if t in seen:
            raise ValueError(f"line {n}: duplicate target {t}")
        seen.add(t)
        rules.append(Rule(t, [w for w in rest.split(" ") if w != ""]))
    return rules


def _read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        raise ValueError(f"cannot read {path}")


def plan_build(rules_path: str, stamps_path: str, goal: str) -> list[str]:
    rules_text = _read(rules_path)
    stamps_text = _read(stamps_path)
    rules = {r.target: r.deps for r in parse_rules(rules_text)}
    stamps = {}
    for n, raw in enumerate(stamps_text.split("\n"), 1):
        ws = [w for w in raw.split(" ") if w != ""]
        if not ws:
            continue
        if len(ws) != 2 or not ws[1] or not all("0" <= c <= "9" for c in ws[1]) or len(ws[1]) > 15:
            raise ValueError(f"stamps line {n}: bad line")
        stamps[ws[0]] = int(ws[1])
    done = {}  # name -> (rebuilt, time)
    on_path = set()
    order = []

    def visit(name):
        if name in done:
            return done[name]
        if name in on_path:
            raise ValueError(f"cycle at {name}")
        if name not in rules:
            if name not in stamps:
                raise ValueError(f"no rule or stamp for {name}")
            done[name] = (False, stamps[name])
            return done[name]
        on_path.add(name)
        results = [visit(d) for d in rules[name]]
        on_path.discard(name)
        mine = stamps.get(name)
        rebuild = mine is None or any(r for r, _ in results) or any(t > mine for _, t in results)
        if rebuild:
            order.append(name)
        done[name] = (rebuild, mine if mine is not None else 0)
        return done[name]

    visit(goal)
    return order
