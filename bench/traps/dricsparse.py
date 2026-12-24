"""Drics signature scanning, copied unchanged from bench/run.py (lines 70-224, December 22, 2026)
so that bench/traps does not change if bench/run.py does."""

import re


# ---------------------------------------------------------------- source scanning

def strip_comments_and_strings(src):
    """Blank out // comments and the contents of string literals, keeping offsets."""
    out = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c == "/" and src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif c == '"':
            out.append('"')
            i += 1
            while i < n and src[i] != '"':
                if src[i] == "\\" and i + 1 < n:
                    out.append("  ")
                    i += 2
                    continue
                out.append("\n" if src[i] == "\n" else " ")
                i += 1
            if i < n:
                out.append('"')
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def skip_ws(s, i):
    while i < len(s) and s[i].isspace():
        i += 1
    return i


def read_balanced(s, i, open_c, close_c):
    """s[i] == open_c; return index just past the matching close_c."""
    depth = 0
    while i < len(s):
        if s[i] == open_c:
            depth += 1
        elif s[i] == close_c:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return -1


def read_type(s, i):
    m = re.compile(r"[A-Za-z_][A-Za-z0-9_]*").match(s, i)
    if not m:
        return None, i
    j = m.end()
    k = skip_ws(s, j)
    if k < len(s) and s[k] == "<":
        end = read_balanced(s, k, "<", ">")
        if end < 0:
            return None, i
        j = end
    return s[i:j], j


def norm_type(t):
    # Drop whitespace, except one space between two words (`Int uses e`).
    t = re.sub(r"\s+", " ", (t or "").strip())
    return re.sub(r" (?![A-Za-z0-9_])|(?<![A-Za-z0-9_]) ", "", t)


def split_top(s):
    parts, depth, cur = [], 0, []
    for k, c in enumerate(s):
        if c in "<([":
            depth += 1
        elif c == ">" and k > 0 and s[k - 1] == "-":
            pass  # the arrow of a function type, `Fn(A) -> R`
        elif c in ">)]":
            depth -= 1
        if c == "," and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(c)
    if "".join(cur).strip():
        parts.append("".join(cur))
    return [p.strip() for p in parts if p.strip()]


def parse_header(src, name):
    """Return {params: [(name, type)], returns, uses: [..], clauses: set} or None."""
    s = strip_comments_and_strings(src)
    m = re.search(r"(?m)^\s*fn\s+" + re.escape(name) + r"\s*\(", s)
    if not m:
        return None
    open_i = m.end() - 1
    close_i = read_balanced(s, open_i, "(", ")")
    if close_i < 0:
        return None
    params = []
    for p in split_top(s[open_i + 1:close_i - 1]):
        pname, _, ptype = p.partition(":")
        params.append((pname.strip(), norm_type(ptype)))
    i = skip_ws(s, close_i)
    returns = "Unit"
    if s.startswith("->", i):
        t, i = read_type(s, skip_ws(s, i + 2))
        returns = norm_type(t)
    i = skip_ws(s, i)
    uses = []
    if re.compile(r"uses\b").match(s, i):
        i += 4
        while True:
            i = skip_ws(s, i)
            mm = re.compile(r"[A-Za-z_][A-Za-z0-9_]*").match(s, i)
            if not mm:
                break
            uses.append(mm.group(0))
            i = skip_ws(s, mm.end())
            if i < len(s) and s[i] == ",":
                i += 1
                continue
            break
    # Contract clauses: scan until the body's `{`. A `{` that belongs to a
    # `match` inside a clause is skipped by tracking pending `match` keywords.
    clauses = set()
    depth, pending_match = 0, 0
    while i < len(s):
        mm = re.compile(r"[A-Za-z_][A-Za-z0-9_]*").match(s, i)
        if mm:
            word = mm.group(0)
            if depth == 0 and word in ("requires", "ensures"):
                clauses.add(word)
            if word == "match":
                pending_match += 1
            i = mm.end()
            continue
        c = s[i]
        if c == "{":
            if depth == 0 and pending_match == 0:
                break
            if pending_match:
                pending_match -= 1
            depth += 1
        elif c == "}":
            depth -= 1
        elif c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        i += 1
    return {"params": params, "returns": returns, "uses": uses, "clauses": clauses}

