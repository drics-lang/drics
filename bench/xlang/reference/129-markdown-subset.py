from dataclasses import dataclass


@dataclass
class Heading:
    level: int
    text: str


@dataclass
class Para:
    text: str


@dataclass
class Bullets:
    items: list[str]


@dataclass
class Code:
    lines: list[str]


Block = Heading | Para | Bullets | Code


def _heading(line):
    k = 0
    while k < len(line) and line[k] == "#":
        k += 1
    if 1 <= k <= 6 and k < len(line) and line[k] == " ":
        return Heading(k, line[k + 1:].strip(" "))
    return None


def parse_blocks(src: str) -> list[Block]:
    lines = src.split("\n")
    bad = []
    tab = next((n for n, l in enumerate(lines, 1) if "\t" in l), None)
    if tab is not None:
        bad.append((tab, f"line {tab}: tab character"))
    opened = None
    for n, l in enumerate(lines, 1):
        if l == "```":
            opened = n if opened is None else None
    if opened is not None:
        bad.append((opened, f"line {opened}: unclosed code block"))
    if bad:
        raise ValueError(min(bad)[1])
    blocks = []
    para, items = [], []
    code = None

    def flush():
        nonlocal para, items
        if para:
            blocks.append(Para(" ".join(para)))
            para = []
        if items:
            blocks.append(Bullets(items))
            items = []

    for n, line in enumerate(lines, 1):
        if code is not None:
            if line == "```":
                blocks.append(Code(code))
                code = None
            else:
                code.append(line)
            continue
        if line == "```":
            flush()
            code = []
            continue
        if line.strip(" ") == "":
            flush()
            continue
        h = _heading(line)
        if h is not None:
            flush()
            blocks.append(h)
        elif line.startswith("- "):
            if para:
                flush()
            items.append(line[2:].strip(" "))
        else:
            if items:
                flush()
            para.append(line.strip(" "))
    flush()
    return blocks


def _esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def render_inline(text: str) -> str:
    out = []
    i = 0
    while i < len(text):
        if text[i] == "`":
            j = text.find("`", i + 1)
            if j > i + 1:
                out.append("<code>" + _esc(text[i + 1:j]) + "</code>")
                i = j + 1
                continue
            out.append("`")
            i += 1
        elif text.startswith("**", i):
            j = text.find("**", i + 2)
            if j > i + 2:
                out.append("<strong>" + render_inline(text[i + 2:j]) + "</strong>")
                i = j + 2
                continue
            out.append("**")
            i += 2
        elif text[i] == "_":
            j = text.find("_", i + 1)
            if j > i + 1:
                out.append("<em>" + render_inline(text[i + 1:j]) + "</em>")
                i = j + 1
                continue
            out.append("_")
            i += 1
        else:
            out.append(_esc(text[i]))
            i += 1
    return "".join(out)


def render_markdown(src: str) -> str:
    parts = []
    for b in parse_blocks(src):
        if isinstance(b, Heading):
            parts.append(f"<h{b.level}>{render_inline(b.text)}</h{b.level}>")
        elif isinstance(b, Para):
            parts.append(f"<p>{render_inline(b.text)}</p>")
        elif isinstance(b, Bullets):
            parts.append("<ul>\n" + "\n".join(f"<li>{render_inline(t)}</li>" for t in b.items) + "\n</ul>")
        else:
            parts.append("<pre><code>" + "\n".join(_esc(l) for l in b.lines) + "</code></pre>")
    return "\n".join(parts)
