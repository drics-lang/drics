#!/usr/bin/env python3
"""Part B: tokens each candidate fix would save, measured by rewriting code and re-counting.

    python3 -I bench/cost/rewrites.py [--jobs 8]

Two kinds of rewrite, both measured with bench/multi/density.py's method (median of 3, haiku):
1. Mechanical: a regex rewrite applied to the code-only text (comments and the model's own tests
   removed) of four corpora: the 55 Drics references and each model's passing Run 8 Drics answers.
   Each rewrite stands for one fix; saved = tokens(before) - tokens(after) over the whole corpus.
2. By hand: whole-file rewrites of affected references in target/cost/rewrites/FIX/NNN-*.drc, each
   compared with the same reference without comments. These use the proposed feature, so most do
   not check with 0.8.1; the ones marked `exists` in FIXES do (they are guide-only fixes).
Writes target/cost/rewrites.json, and the rewritten texts under target/cost/rewrites/mech/.
"""
import concurrent.futures
import glob
import json
import os
import re
import statistics
import sys

COST = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(COST)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, COST)
sys.path.insert(0, os.path.join(BENCH, "guide"))
import count_tokens  # noqa: E402
import segments as S  # noqa: E402

RW = os.path.join(REPO, "target", "cost", "rewrites")

ERR_ARM = r"Err\((\w+)\) => \{?\s*return Err\((.*)\)\s*\}?,?"
NONE_ARM = r"None => \{?\s*return Err\((.*)\)\s*\}?,?"


def _map_err(m):
    e, msg = m.group("e"), m.group("msg")
    return f"{m.group('lhs')}{m.group('expr')}.map_err(fn({e}) {{ {msg} }})?"


def _or_err(m):
    e, msg = m.group("e"), m.group("msg")
    if e != "_" and re.search(r"\b" + re.escape(e) + r"\b", msg):
        return _map_err(m)
    return f"{m.group('lhs')}{m.group('expr')}.or_err({msg})?"


LET_OK = re.compile(r"(?P<lhs>let (?:mut )?\w+ = )match (?P<expr>.+) \{\n\s*Ok\((\w+)\) => \3,\n\s*"
                    r"Err\((?P<e>\w+)\) => \{?\s*return Err\((?P<msg>.*)\)\s*\}?,?\n\s*\}")
SET_OK = re.compile(r"(?P<pre>\n\s*)match (?P<expr>.+) \{\n\s*Ok\((\w+)\) => (?P<lhs2>[\w\[\]. ]+ = )\3,\n\s*"
                    r"Err\((?P<e>\w+)\) => \{?\s*return Err\((?P<msg>.*)\)\s*\}?,?\n\s*\}")
LET_SOME = re.compile(r"(?P<lhs>let (?:mut )?\w+ = )match (?P<expr>.+) \{\n\s*Some\((\w+)\) => \3,\n\s*"
                      r"None => \{?\s*return Err\((?P<msg>.*)\)\s*\}?,?\n\s*\}")


def qmark_existing(t):
    """Guide-only: `?` with `.map_err(fn(e) { .. })` / `.ok_or(..)`, which 0.8.1 has."""
    t = LET_OK.sub(_map_err, t)
    t = SET_OK.sub(lambda m: f"{m.group('pre')}{m.group('lhs2')}{m.group('expr')}.map_err(fn({m.group('e')}) "
                             f"{{ {m.group('msg')} }})?", t)
    return LET_SOME.sub(lambda m: f"{m.group('lhs')}{m.group('expr')}.ok_or({m.group('msg')})?", t)


def qmark_or_err(t):
    """Library: Result.or_err(e) replaces the error (no lambda), plus the existing forms."""
    t = LET_OK.sub(_or_err, t)

    def set_ok(m):
        e, msg = m.group("e"), m.group("msg")
        call = (f".map_err(fn({e}) {{ {msg} }})?" if e != "_" and re.search(r"\b" + e + r"\b", msg)
                else f".or_err({msg})?")
        return f"{m.group('pre')}{m.group('lhs2')}{m.group('expr')}{call}"
    t = SET_OK.sub(set_ok, t)
    return LET_SOME.sub(lambda m: f"{m.group('lhs')}{m.group('expr')}.ok_or({m.group('msg')})?", t)


def var_kw(t):
    return re.sub(r"\blet mut\b", "var", t)


def infer_empty(t):
    return re.sub(r"(\blet (?:mut )?\w+)\s*:\s*[^=\n]+?\s*=\s*(\[\]|Map\(\)|None)(?=\s*$)", r"\1 = \2", t,
                  flags=re.M)


def no_local_types(t):
    return re.sub(r"(\blet (?:mut )?\w+)\s*:\s*[^=\n]+?\s*=", r"\1 =", t)


def slice_from(t):
    return re.sub(r"(\b[\w.\[\]]+?)\.slice\(([^,()]+(?:\([^()]*\))?), \1\.len\(\)\)", r"\1.slice_from(\2)", t)


def in_op(t):
    return re.sub(r"(\b[\w.\[\]]+)\.contains\(([^()]+?)\)", r"\2 in \1", t)


def neg_index(t):
    return re.sub(r"\[(\w+)\.len\(\) - 1\]", "[-1]", t)


def plus_eq(t):
    return re.sub(r"(?m)^(\s*)(\w+) = \2 \+ ", r"\1\2 += ", t)


def lambda_untyped(t):
    def fix(m):
        params = re.sub(r"\s*:\s*[^,]+", "", m.group(1))
        return f"fn({params}) {m.group(3) or ''}{{"
    return re.sub(r"\bfn\(([^)]*)\)\s*(->\s*[^{]+?)?\s*(uses\s+[^{]+)?\{",
                  lambda m: fix(m) if ":" in m.group(1) or m.group(2) else m.group(0), t)


def fill(t):
    """Library: `fill(n, v)` builds a list of n copies of v (Python's `[v] * n`)."""
    def loop(m):
        var, value = m.group("i"), m.group("v")
        if re.search(r"\b" + re.escape(var) + r"\b", value):
            return m.group(0)
        return f"{m.group('ind')}let {m.group('mut') or ''}{m.group('x')} = fill({m.group('n')}, {value})"
    t = re.sub(r"(?m)^(?P<ind>[ \t]*)let (?P<mut>mut )?(?P<x>\w+)(?:\s*:\s*[^=\n]+)? = \[\]\n(?P=ind)for (?P<i>\w+) in "
               r"range\(0, (?P<n>.+)\) \{\n[ \t]*(?P=x)\.push\((?P<v>.+)\)\n(?P=ind)\}", loop, t)

    def mapped(m):
        if m.group("i") != "_" and re.search(r"\b" + re.escape(m.group("i")) + r"\b", m.group("v")):
            return m.group(0)
        return f"fill({m.group('n')}, {m.group('v').strip()})"
    return re.sub(r"range\(0, (?P<n>[^()]+(?:\([^()]*\))?[^()]*)\)\.map\(fn\((?P<i>\w+)(?:: \w+)?\)(?: -> [\w<>]+)? "
                  r"\{ (?P<v>[^{}]+) \}\)", mapped, t)


def enumerate_(t):
    """Library: `xs.enumerate()` -> List<(Int, T)>, 0-based (Python's default)."""
    # 1-based counter bumped at the top of the loop: `let mut n = 0` / for x in e { n = n + 1 ...
    t = re.sub(r"(?m)^(?P<ind>[ \t]*)let mut (?P<n>\w+) = 0\n(?P=ind)for (?P<x>\w+|\(\w+, \w+\)) in (?P<e>.+) \{\n"
               r"(?P<ind2>[ \t]*)(?P=n) (?:= (?P=n) \+ 1|\+= 1)\n",
               lambda m: f"{m.group('ind')}for (ix, {m.group('x')}) in {m.group('e')}.enumerate() {{\n"
                         f"{m.group('ind2')}let {m.group('n')} = ix + 1\n", t)

    # 0-based index bumped as the loop's last line, with no `continue` in the body
    def tail(m):
        if "continue" in m.group("body"):
            return m.group(0)
        return (f"{m.group('ind')}for ({m.group('n')}, {m.group('x')}) in {m.group('e')}.enumerate() {{\n"
                f"{m.group('body')}\n{m.group('ind')}}}")
    return re.sub(r"(?ms)^(?P<ind>[ \t]*)let mut (?P<n>\w+) = 0\n(?P=ind)for (?P<x>\w+) in (?P<e>[^\n]+) \{\n"
                  r"(?P<body>.*?)\n(?P=ind)    (?P=n) (?:= (?P=n) \+ 1|\+= 1)\n(?P=ind)\}", tail, t)


def nested_mut(t):
    """Guide-only (0.8.1 has it): `m[k].push(v)` for `let mut l = m[k]` / `l.push(v)` / `m[k] = l`."""
    return re.sub(r"(?m)^(?P<ind>[ \t]*)let mut (?P<l>\w+) = (?P<c>\w+)\[(?P<k>[^\]\n]+)\]\n(?P=ind)(?P=l)\."
                  r"(?P<op>push|insert|remove)\((?P<a>[^\n]*)\)\n(?P=ind)(?P=c)\[(?P=k)\] = (?P=l)\n",
                  lambda m: f"{m.group('ind')}{m.group('c')}[{m.group('k')}].{m.group('op')}({m.group('a')})\n", t)


MECH = {  # name: (function, kind, what)
    "nested_mut": (nested_mut, "guide", "`m[k].push(v)` in place of copy, push, write back"),
    "fill": (fill, "library", "`fill(n, v)` for a `range`/`push` loop or `range(0, n).map(fn(_) { v })`"),
    "enumerate": (enumerate_, "library", "`for (i, x) in xs.enumerate()` for a hand-kept counter"),
    "qmark_existing": (qmark_existing, "guide", "`?` with `.ok_or(..)` / `.map_err(..)` instead of a 4-line match"),
    "qmark_or_err": (qmark_or_err, "library", "same, plus `Result.or_err(e)` (replace the error, no lambda)"),
    "var_kw": (var_kw, "syntax", "`var x = ..` for `let mut x = ..`"),
    "infer_empty": (infer_empty, "guide (0.8.1 infers it)", "drop the annotation on `let x: T = []` / `Map()` / `None`"),
    "no_local_types": (no_local_types, "guide", "drop every annotation on a `let` (after infer_empty: all optional)"),
    "slice_from": (slice_from, "library", "`s.slice_from(a)` for `s.slice(a, s.len())`"),
    "in_op": (in_op, "syntax", "`x in xs` for `xs.contains(x)`"),
    "neg_index": (neg_index, "semantics", "`xs[-1]` for `xs[xs.len() - 1]`"),
    "plus_eq": (plus_eq, "guide", "`x += e` for `x = x + e`"),
    "lambda_untyped": (lambda_untyped, "guide", "untyped lambdas `fn(x) { .. }`"),
}


def corpora():
    out = {"ref": {os.path.basename(f)[:3]: S.drics_no_comments(open(f).read())
                   for f in sorted(glob.glob(os.path.join(BENCH, "reference", "*.drc")))}}
    for m in ("haiku", "sonnet", "opus"):
        d = os.path.join(REPO, "target", "multi", "results", "drics", m)
        fs = {}
        for f in sorted(glob.glob(os.path.join(d, "feedback", "*.drc"))):
            t = os.path.basename(f)[:-4]
            if json.load(open(os.path.join(d, "records", t + ".json")))["pass_feedback"]:
                fs[t[:3]] = S.drics_no_tests(S.drics_no_comments(open(f).read()))
        out[m] = fs
    return out


def main(argv):
    jobs = int(argv[argv.index("--jobs") + 1]) if "--jobs" in argv else 8
    os.makedirs(os.path.join(RW, "mech"), exist_ok=True)
    texts, changed = {}, {}
    for c, fs in corpora().items():
        before = "\n\n".join(fs[k] for k in sorted(fs))
        texts[f"mech/{c}/before"] = before
        for name, (fn, _, _) in MECH.items():
            after_fs = {k: fn(v) for k, v in fs.items()}
            changed[f"{c}/{name}"] = sorted(k for k in fs if after_fs[k] != fs[k])
            texts[f"mech/{c}/{name}"] = "\n\n".join(after_fs[k] for k in sorted(fs))
    refs = {os.path.basename(f)[:3]: f for f in glob.glob(os.path.join(BENCH, "reference", "*.drc"))}
    manual = {}
    for fix in sorted(os.listdir(RW)):
        if fix == "mech" or not os.path.isdir(os.path.join(RW, fix)):
            continue
        for f in sorted(glob.glob(os.path.join(RW, fix, "*.drc"))):
            k = os.path.basename(f)[:3]
            texts[f"manual/{fix}/{k}/before"] = S.drics_no_comments(open(refs[k]).read())
            texts[f"manual/{fix}/{k}/after"] = S.drics_no_comments(open(f).read())
            manual.setdefault(fix, []).append(k)
    for k, v in texts.items():
        if k.startswith("mech/"):
            open(os.path.join(RW, "mech", k[5:].replace("/", "__") + ".drc"), "w").write(v)
    base = statistics.median(count_tokens.prompt_tokens(S.PREFIX, "haiku") for _ in range(5))
    keys = sorted(texts)

    def one(k):
        raw = sorted(count_tokens.prompt_tokens(S.PREFIX + texts[k], "haiku") for _ in range(3))
        return raw[1] - base

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        tok = dict(zip(keys, pool.map(one, keys)))
    res = {"baseline": base, "tokens": tok, "changed": changed, "manual": manual,
           "mech_kinds": {k: [v[1], v[2]] for k, v in MECH.items()}}
    json.dump(res, open(os.path.join(REPO, "target", "cost", "rewrites.json"), "w"), indent=2)
    print("| Fix | Kind | ref | haiku | sonnet | opus |")
    for name, (_, kind, what) in MECH.items():
        cells = []
        for c in ("ref", "haiku", "sonnet", "opus"):
            saved = tok[f"mech/{c}/before"] - tok[f"mech/{c}/{name}"]
            cells.append(f"{saved} ({len(changed[c + '/' + name])} files)")
        print(f"| {name} | {kind} | " + " | ".join(cells) + " |")
    for fix, ks in manual.items():
        s = sum(tok[f"manual/{fix}/{k}/before"] - tok[f"manual/{fix}/{k}/after"] for k in ks)
        print(f"manual {fix}: {s} over {ks}: " + ", ".join(
            f"{k} {tok[f'manual/{fix}/{k}/before']}->{tok[f'manual/{fix}/{k}/after']}" for k in ks))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
