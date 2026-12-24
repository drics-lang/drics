from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Raw:
    text: str


@dataclass
class Subst:
    name: str
    filters: list[str]


@dataclass
class Each:
    item: str
    source: str
    body: list[Node]


Node = Raw | Subst | Each


@dataclass
class Word:
    text: str


@dataclass
class Words:
    items: list[str]


Val = Word | Words


def _ident(s):
    return s != "" and ("a" <= s[0] <= "z" or s[0] == "_") and all(
        "a" <= c <= "z" or "0" <= c <= "9" or c == "_" for c in s)


def parse_template(src: str) -> list[Node]:
    stack = [[]]
    opens = []
    i = 0
    raw = ""
    while i < len(src):
        two = src[i:i + 2]
        if two not in ("{{", "{%"):
            raw += src[i]
            i += 1
            continue
        if raw:
            stack[-1].append(Raw(raw))
            raw = ""
        close = "}}" if two == "{{" else "%}"
        j = src.find(close, i + 2)
        if j < 0:
            raise ValueError(f"unclosed tag at {i}")
        inner = src[i + 2:j]
        if two == "{{":
            parts = [p.strip(" ") for p in inner.split("|")]
            if not all(_ident(p) for p in parts):
                raise ValueError(f"bad tag at {i}")
            stack[-1].append(Subst(parts[0], parts[1:]))
        else:
            words = [w for w in inner.split(" ") if w != ""]
            if len(words) == 4 and words[0] == "for" and words[2] == "in" and _ident(words[1]) and _ident(words[3]):
                opens.append((i, words[1], words[3]))
                stack.append([])
            elif words == ["endfor"]:
                if not opens:
                    raise ValueError(f"unexpected endfor at {i}")
                _, item, source = opens.pop()
                body = stack.pop()
                stack[-1].append(Each(item, source, body))
            else:
                raise ValueError(f"bad tag at {i}")
        i = j + 2
    if raw:
        stack[-1].append(Raw(raw))
    if opens:
        raise ValueError(f"unclosed for at {opens[-1][0]}")
    return stack[0]


def _lookup(name, scopes, ctx):
    for n, v in reversed(scopes):
        if n == name:
            return v
    if name in ctx:
        return ctx[name]
    raise ValueError(f"unknown variable {name}")


def _filter(f, v):
    if f in ("upper", "lower", "trim"):
        if not isinstance(v, Word):
            raise ValueError(f"filter {f} needs text")
        return Word(v.text.upper() if f == "upper" else v.text.lower() if f == "lower" else v.text.strip(" "))
    if f == "len":
        return Word(str(len(v.text) if isinstance(v, Word) else len(v.items)))
    if f == "join":
        if not isinstance(v, Words):
            raise ValueError("filter join needs a list")
        return Word(", ".join(v.items))
    raise ValueError(f"unknown filter {f}")


def _render(nodes, ctx, scopes, out):
    for nd in nodes:
        if isinstance(nd, Raw):
            out.append(nd.text)
        elif isinstance(nd, Subst):
            v = _lookup(nd.name, scopes, ctx)
            for f in nd.filters:
                v = _filter(f, v)
            if not isinstance(v, Word):
                raise ValueError(f"not text: {nd.name}")
            out.append(v.text)
        else:
            v = _lookup(nd.source, scopes, ctx)
            if not isinstance(v, Words):
                raise ValueError(f"not a list: {nd.source}")
            for it in v.items:
                scopes.append((nd.item, Word(it)))
                _render(nd.body, ctx, scopes, out)
                scopes.pop()


def render(nodes: list[Node], ctx: dict[str, Val]) -> str:
    out = []
    _render(nodes, ctx, [], out)
    return "".join(out)


def render_template(src: str, ctx: dict[str, Val]) -> str:
    return render(parse_template(src), ctx)
