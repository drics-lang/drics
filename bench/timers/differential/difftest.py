#!/usr/bin/env python3
"""Clock (d): the checker differential test (docs/PRODUCTION.md line 463, bench/timers/POLICY.md).

Generates random, well-scoped core Drics programs, checks each one with
  * the Lean model's executable checker (proofs/: `lake build drics-core-check`), whose `ok: true`
    is backed by the theorem `Drics.Check.infer_sound` (HasType Mode.paper), and
  * the frozen Rust compiler, `bench/timers/bin/drics-<version> check`, on a translation of the
    program into surface Drics,
and logs every disagreement.

Program shape (the fragment both languages share):
  records and enums (generic, recursive, with function fields), primitives `op_ℓ : ι → ι`
  (translated to surface functions `fn opN(x: ι) -> ι uses ℓ`), top-level functions
  `fn f<T: B.., e..>(x: τ) -> R uses E` (core: `let f = Λα:B̄..Λe.. ((λx:τ. body) : τ →E∪{Panic} R)`),
  and a main term built from variables, Int/Bool/Unit literals, λ, application, let, if, tuples,
  projection, ==, <, record values, primitive calls, calls of the top-level functions (type and
  effect arguments inferred on both sides) and abort at a written type (surface: `{ let a: T = abort_(()); a }`,
  with a generic `abort_` that indexes an empty list). Providers and `with` are not in the surface language and are not generated.

For each program:
  Lean rejects, Rust rejects   -> agree
  Lean accepts                 -> the surface program declares `fn main_t() -> T uses E` with
                                  Lean's T and E (visible labels); Rust must accept it, must reject
                                  it with each label of E removed, and must reject a wrong T.
  Lean rejects, Rust accepts   -> expected if the reason is a documented extra acceptance of the
                                  surface checker (B6 covariance: Lean's relaxed mode accepts; the
                                  core's value restriction on record fields; holes the core cannot
                                  infer), else UNEXPECTED: a potential soundness bug, minimized. Two disagreements this driver
                                  found are grouped under their own names (minimized, SERIOUS):
                                  UNSOUND_RUST_RECORD_COVARIANCE, UNSOUND_RUST_BOUND and
                                  KNOWN_RUST_LITERAL_RETURN_EFFECTS_UNCHECKED. A bound that
                                  Lean's check cannot decide within its depth limit (a
                                  non-regular recursive declaration) is
                                  EXPECTED_LEAN_BOUND_DEPTH_LIMIT: an incompleteness of Lean.

Usage:
  python3 -I bench/timers/differential/difftest.py [--minutes M] [--seed S] [--count N]
      [--bin bench/timers/bin/drics-0.9.14] [--lean proofs/.lake/build/bin/drics-core-check]
      [--log bench/timers/differential/logs/run-<time>.jsonl] [--no-minimize] [--show N]
      [--max-minimize N]
Run it on CPUs 0-7 (`taskset -c 0-7 nice -n 19 ...`); the quality clocks own 8-11. It does not
start or record a clock: that is the coordinator's step under bench/timers/POLICY.md.
The summary goes to stdout at the end, every disagreement to the log (one JSON object a line).
"""

import hashlib
import json
import os
import random
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))

LABELS = ["Io", "File", "Clock", "Env", "Net", "Random"]  # the surface's labels (no Db, Unsafe)
BASES = ["Int", "Bool", "Unit", "Str"]
BOUNDS = ["Eq", "Ord", "Key"]


def arg(name, default):
    if name in sys.argv:
        return sys.argv[sys.argv.index(name) + 1]
    return default


def newest_frozen():
    bindir = os.path.join(ROOT, "bench", "timers", "bin")
    best = None
    for f in os.listdir(bindir):
        if f.startswith("drics-") and f[6:7].isdigit():
            v = tuple(int(x) for x in f[6:].split("."))
            if best is None or v > best[0]:
                best = (v, os.path.join(bindir, f))
    return best[1]


# ---------------------------------------------------------------------------------------------
# Types: ("base", b) ("arr", a, frozenset(effects), b) ("prod", (..)) ("named", R, (..))
#        ("list", t) ("option", t) ("tvar", name).  Effects: labels and effect-variable names.

def T(b):
    return ("base", b)


def arr(a, e, b):
    return ("arr", a, frozenset(e), b)


def subst_ty(t, s):
    k = t[0]
    if k == "base":
        return t
    if k == "tvar":
        return s.get(t[1], t)
    if k == "arr":
        e = set()
        for x in t[2]:
            r = s.get(x)
            if r is None:
                e.add(x)
            else:
                e |= r
        return ("arr", subst_ty(t[1], s), frozenset(e), subst_ty(t[3], s))
    if k == "prod":
        return ("prod", tuple(subst_ty(x, s) for x in t[1]))
    if k == "named":
        return ("named", t[1], tuple(subst_ty(x, s) for x in t[2]))
    return (k, subst_ty(t[1], s))


def tvars_of(t, acc):
    k = t[0]
    if k == "tvar":
        acc.add(t[1])
    elif k == "arr":
        tvars_of(t[1], acc)
        tvars_of(t[3], acc)
        for x in t[2]:
            if x not in LABELS:
                acc.add(x)
    elif k == "prod":
        for x in t[1]:
            tvars_of(x, acc)
    elif k == "named":
        for x in t[2]:
            tvars_of(x, acc)
    elif k in ("list", "option"):
        tvars_of(t[1], acc)
    return acc


# ---------------------------------------------------------------------------------------------
# Programs. A term is a tuple:
#  ("var", x) ("int", n) ("bool", b) ("unit",) ("lam", x, ty, body, ret) ("app", f, a)
#  ("let", x, t1, t2) ("if", c, a, b) ("op", o, t) ("abort", ty) ("tup", [..]) ("proj", t, i)
#  ("eq", a, b) ("lt", a, b) ("rec", R, [..]) ("call", f, arg)
# A program: {"ops": [(label, tin, tout)], "decls": [decl], "fns": [fn], "main": term}
#  decl: {"kind": "record"|"enum", "params": [A0..], "fields": [ty] | "variants": [[ty]]}
#  fn:   {"name", "tps": [(name, bounds)], "eps": [name], "x", "pty", "ret", "eff": set, "body"}

class Gen:
    def __init__(self, rng):
        self.r = rng
        self.fresh = 0

    def name(self, p="x"):
        self.fresh += 1
        return "%s%d" % (p, self.fresh)

    def effset(self, evars):
        r = self.r
        e = set()
        for _ in range(r.choice([0, 0, 1, 1, 2])):
            e.add(r.choice(LABELS))
        if evars and r.random() < 0.5:
            e.add(r.choice(evars))
        return e

    def ty(self, d, tvars, evars, decls, self_ok=None):
        r = self.r
        opts = ["base"] * 6 + ["arr"] * 3 + ["prod"] * 2
        if decls:
            opts += ["named"] * 2
        if tvars:
            opts += ["tvar"] * 3
        opts += ["list", "option"]
        if d <= 0:
            opts = ["base"] * 3 + (["tvar"] if tvars else [])
        k = r.choice(opts)
        if k == "base":
            return T(r.choice(BASES))
        if k == "tvar":
            return ("tvar", r.choice(tvars))
        if k == "arr":
            return arr(self.ty(d - 1, tvars, evars, decls), self.effset(evars),
                       self.ty(d - 1, tvars, evars, decls))
        if k == "prod":
            return ("prod", tuple(self.ty(d - 1, tvars, evars, decls)
                                  for _ in range(r.choice([2, 2, 3]))))
        if k == "named":
            R = r.randrange(len(decls))
            if decls[R] is None:
                return T("Int")
            return ("named", R, tuple(self.ty(d - 1, tvars, evars, decls)
                                      for _ in decls[R]["params"]))
        return (k, self.ty(d - 1, tvars, evars, decls))

    # -- declarations and primitives
    def program_sig(self):
        r = self.r
        ops = [(r.choice(LABELS), r.choice(BASES), r.choice(BASES)) for _ in range(r.randint(2, 5))]
        nd = r.choice([0, 1, 1, 2, 2, 3])
        decls = [None] * nd
        shapes = [dict(kind=r.choice(["record", "record", "enum"]),
                       params=["A%d" % i for i in range(r.choice([0, 0, 1, 2]))]) for _ in range(nd)]
        for i in range(nd):
            decls[i] = dict(shapes[i])
        for i in range(nd):
            ps = shapes[i]["params"]

            def fty():
                t = self.ty(2, ps, [], decls)
                if r.random() < 0.15:  # recursion through a container
                    t = (r.choice(["list", "option"]), ("named", i, tuple(("tvar", p) for p in ps)))
                return t
            if shapes[i]["kind"] == "record":
                fs = [fty() for _ in range(r.randint(1, 3))]
                for p in ps:  # every parameter is used
                    if not any(p in tvars_of(f, set()) for f in fs):
                        fs.append(("tvar", p))
                decls[i]["fields"] = fs
            else:
                vs = [[fty() for _ in range(r.choice([0, 1, 1, 2]))] for _ in range(r.randint(1, 3))]
                for p in ps:
                    if not any(p in tvars_of(f, set()) for v in vs for f in v):
                        vs[0].append(("tvar", p))
                decls[i]["variants"] = vs
        return ops, decls

    # -- terms
    def valuable(self, t, decls, depth=3):
        k = t[0]
        if depth < 0:
            return False
        if k == "base":
            return t[1] in ("Int", "Bool", "Unit")
        if k == "arr":
            return True
        if k == "prod":
            return all(self.valuable(x, decls, depth - 1) for x in t[1])
        if k == "named":
            d = decls[t[1]]
            if d["kind"] != "record":
                return False
            s = dict(zip(d["params"], t[2]))
            return all(self.valuable(subst_ty(f, s), decls, depth - 1) for f in d["fields"])
        return False

    def value(self, ctx, t, P, d):
        k = t[0]
        r = self.r
        if k == "base":
            return {"Int": ("int", r.randint(-3, 9)), "Bool": ("bool", r.random() < 0.5),
                    "Unit": ("unit",)}[t[1]]
        if k == "arr":
            x = self.name()
            return ("lam", x, t[1], self.term(ctx + [(x, t[1])], t[3], P, d - 1), t[3])
        if k == "prod":
            return ("tup", [self.value(ctx, x, P, d - 1) for x in t[1]])
        if k == "named":
            dcl = P["decls"][t[1]]
            s = dict(zip(dcl["params"], t[2]))
            return ("rec", t[1], [self.value(ctx, subst_ty(f, s), P, d - 1) for f in dcl["fields"]])
        raise ValueError(t)

    def any_ty(self, P, tvars):
        return self.ty(2, tvars, [], P["decls"])

    def term(self, ctx, t, P, d):
        """A term intended to have type t in context ctx (a list of (name, type), innermost last)."""
        r = self.r
        tvars = P["_tvars"]
        opts = []
        vs = [x for (x, xt) in ctx if xt == t]
        if vs:
            opts += ["var"] * 4
        k = t[0]
        if k == "base" and t[1] in ("Int", "Bool", "Unit"):
            opts += ["lit"] * 3
        if k == "arr":
            opts += ["lam"] * 4
        if k == "prod":
            opts += ["tup"] * 4
        if k == "named" and self.valuable(t, P["decls"]):
            opts += ["rec"] * 3
        if k == "base" and any(o[2] == t[1] for o in P["ops"]):
            opts += ["op"] * 3
        if k == "base" and t[1] == "Bool":
            opts += ["eq", "lt"] * 2
        inscope = set(x for (x, _) in ctx)
        calls = [f for f in P["_fns"] if f["name"] in inscope and self.unify_ret(f, t) is not None]
        if calls:
            opts += ["call"] * 3
        if d > 0:
            opts += ["app", "let", "if", "proj"]
        elif d > -3:  # depth exhausted: only formers whose size the type bounds
            opts = [o for o in opts if o in ("var", "lit", "lam", "tup", "rec")]
        else:  # a record whose fields return it would recurse without end
            opts = [o for o in opts if o == "var"]
        if not opts or r.random() < 0.04:
            opts += ["abort"]
        c = r.choice(opts)
        if c == "var":
            return ("var", r.choice(vs))
        if c == "lit":
            return self.value(ctx, t, P, d)
        if c == "lam":
            x = self.name()
            return ("lam", x, t[1], self.term(ctx + [(x, t[1])], t[3], P, d - 1), t[3])
        if c == "tup":
            return ("tup", [self.term(ctx, x, P, d - 1) for x in t[1]])
        if c == "rec":
            return self.value(ctx, t, P, d)
        if c == "op":
            o = r.choice([i for i, op in enumerate(P["ops"]) if op[2] == t[1]])
            return ("op", o, self.term(ctx, T(P["ops"][o][1]), P, d - 1))
        if c in ("eq", "lt"):
            a = self.any_ty(P, tvars) if r.random() < 0.6 else r.choice([T("Int"), T("Bool"), T("Unit")])
            return (c, self.term(ctx, a, P, d - 1), self.term(ctx, a, P, d - 1))
        if c == "call":
            f = r.choice(calls)
            s = self.unify_ret(f, t)
            for (n, bs) in f["tps"]:
                if n not in s:
                    s[n] = self.bounded_ty(bs, P, tvars)
            for n in f["eps"]:
                s[n] = frozenset(self.effset([]))
            return ("call", f["name"], self.term(ctx, subst_ty(f["pty"], s), P, d - 1))
        if c == "app":
            a = self.any_ty(P, tvars)
            return ("app", self.term(ctx, arr(a, self.effset([]), t), P, d - 1), self.term(ctx, a, P, d - 1))
        if c == "let":
            a = self.any_ty(P, tvars)
            x = self.name()
            return ("let", x, self.term(ctx, a, P, d - 1), self.term(ctx + [(x, a)], t, P, d - 1))
        if c == "if":
            return ("if", self.term(ctx, T("Bool"), P, d - 1), self.term(ctx, t, P, d - 1),
                    self.term(ctx, t, P, d - 1))
        if c == "proj":
            n = r.choice([2, 3])
            i = r.randrange(n)
            ts = [self.any_ty(P, tvars) for _ in range(n)]
            ts[i] = t
            return ("proj", self.term(ctx, ("prod", tuple(ts)), P, d - 1), i)
        return ("abort", t)

    def bounded_ty(self, bs, P, tvars):
        r = self.r
        if "Key" in bs:
            return T(r.choice(["Int", "Bool", "Str"]))
        if "Ord" in bs:
            return r.choice([T("Int"), T("Bool"), T("Str"), ("prod", (T("Int"), T("Bool")))])
        if "Eq" in bs:
            return r.choice([T("Int"), T("Unit"), ("list", T("Int")), ("prod", (T("Unit"), T("Bool")))])
        return self.any_ty(P, tvars)

    def unify_ret(self, f, t):
        s = {}

        def go(p, a):
            if p[0] == "tvar" and p[1] in [n for (n, _) in f["tps"]]:
                if p[1] in s:
                    return s[p[1]] == a
                s[p[1]] = a
                return True
            if p[0] != a[0]:
                return False
            if p[0] == "base":
                return p == a
            if p[0] == "tvar":
                return p == a
            if p[0] == "arr":
                return go(p[1], a[1]) and go(p[3], a[3]) and \
                    frozenset(x for x in p[2] if x in LABELS) == a[2]
            if p[0] == "prod":
                return len(p[1]) == len(a[1]) and all(go(x, y) for x, y in zip(p[1], a[1]))
            if p[0] == "named":
                return p[1] == a[1] and all(go(x, y) for x, y in zip(p[2], a[2]))
            return go(p[1], a[1])
        if any(x not in LABELS for x in tvars_of(f["ret"], set()) if x in f["eps"]):
            return None
        return s if go(f["ret"], t) else None


# ---------------------------------------------------------------------------------------------
# Translation to the core (JSON for drics-core-check)

def eff_json(e, tb):
    out = []
    for x in sorted(e, key=str):
        if x in LABELS or x in ("Panic", "Div", "Db", "Unsafe"):
            out.append(x)
        else:
            out.append(tb.index(x))
    return out


def ty_json(t, tb):
    """tb: type binders, innermost first (names); a record's parameters are A0.. -> index i."""
    k = t[0]
    if k == "base":
        return {"base": t[1]}
    if k == "tvar":
        return {"tvar": tb.index(t[1])}
    if k == "arr":
        # a surface `Fn(A) -> B uses E` may panic: Panic is inferred, never written (§2.3 table)
        return {"arr": [ty_json(t[1], tb), eff_json(set(t[2]) | {"Panic"}, tb), ty_json(t[3], tb)]}
    if k == "prod":
        return {"prod": [ty_json(x, tb) for x in t[1]]}
    if k == "named":
        return {"named": [t[1], [ty_json(x, tb) for x in t[2]]]}
    return {k: ty_json(t[1], tb)}


OPTS = {}


def tm_json(t, env, tb, P):
    k = t[0]
    if k == "var":
        return {"var": env.index(t[1])}
    if k == "int":
        return {"int": t[1]}
    if k == "bool":
        return {"bool": t[1]}
    if k == "unit":
        return "unit"
    if k == "lam":
        # the result type is written on both sides: a surface literal without one would discard
        # its value where Unit is expected (functions.md [fn.return.none], errata E4)
        body = tm_json(t[3], [t[1]] + env, tb, P)
        if OPTS.get("drop_arrow_lam_ret") and t[4][0] == "arr":
            return {"lam": [ty_json(t[2], tb), body]}
        body = {"asc": [body, ty_json(t[4], tb)]}
        # A surface literal may panic, as a written `Fn` type may (ty_json): Panic is inferred,
        # never written (§2.3 table), so the literal's latent effect carries it too, as the
        # written type it is compared with does. Without it a pure literal's type
        # `Fn(A) -> B uses {}` never equals the written `Fn(A) -> B` (`uses {Panic}`) under the
        # invariance of record and enum arguments (0.9.18: 8 of the 26 cases grouped as
        # UNSOUND_RUST_RECORD_COVARIANCE in run-20261223-213706). `if true { b } else { abort }`
        # is `b` with Panic added to its effect: the two branches have the same type.
        body = {"if": [{"bool": True}, body, {"abort": ty_json(t[4], tb)}]}
        return {"lam": [ty_json(t[2], tb), body]}
    if k == "app":
        return {"app": [tm_json(t[1], env, tb, P), tm_json(t[2], env, tb, P)]}
    if k == "let":
        return {"let": [tm_json(t[2], env, tb, P), tm_json(t[3], [t[1]] + env, tb, P)]}
    if k == "if":
        return {"if": [tm_json(x, env, tb, P) for x in t[1:]]}
    if k == "op":
        return {"op": [t[1], tm_json(t[2], env, tb, P)]}
    if k == "abort":
        return {"abort": ty_json(t[1], tb)}
    if k == "tup":
        return {"tup": [tm_json(x, env, tb, P) for x in t[1]]}
    if k == "proj":
        return {"proj": [tm_json(t[1], env, tb, P), t[2]]}
    if k in ("eq", "lt"):
        return {k: [tm_json(t[1], env, tb, P), tm_json(t[2], env, tb, P)]}
    if k == "rec":
        return {"rec": [t[1], None, [tm_json(x, env, tb, P) for x in t[2]]]}
    if k == "call":
        f = next(f for f in P["fns"] if f["name"] == t[1])
        h = {"var": env.index(t[1])}
        for _ in f["tps"]:
            h = {"tapp": [h, None]}
        for _ in f["eps"]:
            h = {"eapp": [h, None]}
        return {"app": [h, tm_json(t[2], env, tb, P)]}
    raise ValueError(t)


def fn_binders(f):
    return [n for (n, _) in f["tps"]] + list(f["eps"])


def fn_json(f, env, P, asc=True):
    bnd = fn_binders(f)
    tb = list(reversed(bnd))
    body = {"lam": [ty_json(f["pty"], tb), tm_json(f["body"], [f["x"]] + env, tb, P)]}
    if asc:
        body = {"asc": [body, {"arr": [ty_json(f["pty"], tb), eff_json(set(f["eff"]) | {"Panic"}, tb),
                                       ty_json(f["ret"], tb)]}]}
    for n in reversed(f["eps"]):
        body = {"elam": body}
    for (n, bs) in reversed(f["tps"]):
        body = {"tlam": [bs, body]}
    # tlam for the outermost binder must be outermost: binders listed tps then eps, so wrap
    # in reverse order (innermost first). Fix the order: eps are inner, tps outer.
    return body


def sig_json(P):
    decls = []
    for d in P["decls"]:
        tb = None
        n = len(d["params"])
        # inside a declaration the parameter A_i is index i (instArgs)
        tbl = list(d["params"])
        if d["kind"] == "record":
            decls.append({"record": [n, [ty_json(f, tbl) for f in d["fields"]]]})
        else:
            decls.append({"enum": [n, [[ty_json(f, tbl) for f in v] for v in d["variants"]]]})
    return {"ops": [list(o) for o in P["ops"]], "decls": decls}


def core_json(P, main=None, upto=None, last_noasc=None):
    """The whole program as one core term: let f0 = F0 in … in main."""
    fns = P["fns"] if upto is None else P["fns"][:upto]
    env = []
    lets = []
    for f in fns:
        lets.append(fn_json(f, env, P))
        env = [f["name"]] + env
    if last_noasc is not None:
        body = fn_json(last_noasc, env, P, asc=False)
    else:
        body = tm_json(P["main"] if main is None else main, env, [], P)
    for fj in reversed(lets):
        body = {"let": [fj, body]}
    return {"sig": sig_json(P), "term": body}


def ty_from_json(j, tb):
    (k, v), = j.items()
    if k == "base":
        return T(v)
    if k == "tvar":
        return ("tvar", tb[v])
    if k == "arr":
        return ("arr", ty_from_json(v[0], tb),
                frozenset(x if isinstance(x, str) else tb[x] for x in v[1] if x not in ("Panic", "Div")),
                ty_from_json(v[2], tb))
    if k == "prod":
        return ("prod", tuple(ty_from_json(x, tb) for x in v))
    if k == "named":
        return ("named", v[0], tuple(ty_from_json(x, tb) for x in v[1]))
    if k in ("list", "option"):
        return (k, ty_from_json(v, tb))
    raise ValueError(j)


# ---------------------------------------------------------------------------------------------
# Translation to surface Drics

def decl_name(P, R):
    return ("R%d" if P["decls"][R]["kind"] == "record" else "E%d") % R


def s_eff(e):
    labs = [x for x in LABELS if x in e]
    vs = sorted(x for x in e if x not in LABELS and x not in ("Panic", "Div", "Db", "Unsafe"))
    return labs + vs


def s_ty(t, P):
    k = t[0]
    if k == "base":
        return t[1]
    if k == "tvar":
        return t[1]
    if k == "arr":
        e = s_eff(t[2])
        s = "Fn(%s) -> %s" % (s_ty(t[1], P), s_ty(t[3], P))
        if e:
            s += " uses " + ", ".join(e)
        return "(" + s + ")"
    if k == "prod":
        return "(" + ", ".join(s_ty(x, P) for x in t[1]) + ")"
    if k == "named":
        n = decl_name(P, t[1])
        if t[2]:
            n += "<" + ", ".join(s_ty(x, P) for x in t[2]) + ">"
        return n
    if k == "list":
        return "List<%s>" % s_ty(t[1], P)
    if k == "option":
        return "Option<%s>" % s_ty(t[1], P)
    raise ValueError(t)


def s_tm(t, P):
    k = t[0]
    if k == "var":
        return t[1]
    if k == "int":
        return str(t[1]) if t[1] >= 0 else "(%d)" % t[1]
    if k == "bool":
        return "true" if t[1] else "false"
    if k == "unit":
        return "()"
    if k == "lam":
        return "(fn(%s: %s) -> %s { %s })" % (t[1], s_ty(t[2], P), s_ty(t[4], P), s_tm(t[3], P))
    if k == "app":
        return "(%s)(%s)" % (s_tm(t[1], P), s_tm(t[2], P))
    if k == "let":
        return "{ let %s = %s; %s }" % (t[1], s_tm(t[2], P), s_tm(t[3], P))
    if k == "if":
        return "(if %s { %s } else { %s })" % (s_tm(t[1], P), s_tm(t[2], P), s_tm(t[3], P))
    if k == "op":
        return "op%d(%s)" % (t[1], s_tm(t[2], P))
    if k == "abort":
        return "{ let a: %s = abort_(()); a }" % s_ty(t[1], P)
    if k == "tup":
        return "(" + ", ".join(s_tm(x, P) for x in t[1]) + ")"
    if k == "proj":
        return "(%s).%d" % (s_tm(t[1], P), t[2])
    if k == "eq":
        return "(%s == %s)" % (s_tm(t[1], P), s_tm(t[2], P))
    if k == "lt":
        return "(%s < %s)" % (s_tm(t[1], P), s_tm(t[2], P))
    if k == "rec":
        d = P["decls"][t[1]]
        return "%s { %s }" % (decl_name(P, t[1]), ", ".join(
            "f%d: %s" % (i, s_tm(x, P)) for i, x in enumerate(t[2])))
    if k == "call":
        return "%s(%s)" % (t[1], s_tm(t[2], P))
    raise ValueError(t)


DEFAULT = {"Int": "0", "Bool": "true", "Unit": "()", "Str": '""'}


def surface(P, main_sig):
    """main_sig: ("typed", T, E) or ("open",)."""
    out = []
    for R, d in enumerate(P["decls"]):
        ps = "<" + ", ".join(d["params"]) + ">" if d["params"] else ""
        if d["kind"] == "record":
            out.append("type %s%s { %s }" % (decl_name(P, R), ps, ", ".join(
                "f%d: %s" % (i, s_ty(f, P)) for i, f in enumerate(d["fields"]))))
        else:
            vs = []
            for j, v in enumerate(d["variants"]):
                vs.append("V%d_%d" % (R, j) + ("(" + ", ".join(s_ty(f, P) for f in v) + ")" if v else ""))
            out.append("enum %s%s { %s }" % (decl_name(P, R), ps, ", ".join(vs)))
    for i, (l, a, b) in enumerate(P["ops"]):
        out.append("fn op%d(x: %s) -> %s uses %s { %s }" % (i, a, b, l, DEFAULT[b]))
    out.append("fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }")
    for f in P["fns"]:
        tps = []
        for (n, bs) in f["tps"]:
            tps.append(n + (": " + " + ".join(bs) if bs else ""))
        gen = "<" + ", ".join(tps) + ">" if tps else ""
        e = s_eff(f["eff"])
        out.append("fn %s%s(%s: %s) -> %s%s { %s }" % (
            f["name"], gen, f["x"], s_ty(f["pty"], P), s_ty(f["ret"], P),
            (" uses " + ", ".join(e)) if e else "", s_tm(f["body"], P)))
    if main_sig[0] == "typed":
        e = s_eff(main_sig[2])
        out.append("fn main_t() -> %s%s { %s }" % (s_ty(main_sig[1], P),
                                                   (" uses " + ", ".join(e)) if e else "", s_tm(P["main"], P)))
    else:
        out.append("fn main_t() uses %s { let r = %s }" % (", ".join(LABELS), s_tm(P["main"], P)))
    return "\n".join(out) + "\n"


# ---------------------------------------------------------------------------------------------
# The two checkers

class Lean:
    TIMEOUT = 20.0

    def __init__(self, path):
        self.path = path
        self.start()

    def start(self):
        self.p = subprocess.Popen([self.path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def check(self, req):
        import select
        self.p.stdin.write(json.dumps(req) + "\n")
        self.p.stdin.flush()
        r, _, _ = select.select([self.p.stdout], [], [], self.TIMEOUT)
        if not r:  # the (unverified) elaborator is too slow: restart, count it
            self.p.kill()
            self.p.wait()
            self.start()
            return {"ok": False, "why": "LEAN_TIMEOUT", "relaxed": False}
        return json.loads(self.p.stdout.readline())


class Rust:
    def __init__(self, path, work):
        self.path = path
        self.work = work
        self.n = 0

    def check(self, src):
        self.n += 1
        f = os.path.join(self.work, "p.drc")
        with open(f, "w") as h:
            h.write(src)
        try:
            p = subprocess.run([self.path, "check", f, "--json"], capture_output=True, text=True,
                               timeout=20, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            return {"ok": None, "codes": ["TIMEOUT"], "msgs": []}
        codes, msgs = [], []
        try:
            for d in json.loads(p.stdout).get("diagnostics", []):
                if d.get("severity") == "error":
                    codes.append(d.get("code"))
                    msgs.append("%s line %s: %s" % (d.get("code"), d.get("line"), d.get("message")))
        except Exception:
            codes.append("NOJSON")
            msgs.append((p.stdout + p.stderr)[-500:])
        if p.returncode not in (0, 1) or "panicked" in p.stderr:
            return {"ok": None, "codes": ["CRASH:%d" % p.returncode], "msgs": [p.stderr[-500:]]}
        return {"ok": p.returncode == 0 and not codes, "codes": codes, "msgs": msgs}


# ---------------------------------------------------------------------------------------------
# Generation of one program

def gen_program(rng, lean):
    g = Gen(rng)
    ops, decls = g.program_sig()
    P = {"ops": ops, "decls": decls, "fns": [], "_fns": [], "_tvars": []}
    for i in range(rng.choice([0, 1, 1, 2, 3])):
        for _try in range(4):
            tps = [("T%d_%d" % (i, j), sorted(rng.sample(BOUNDS, rng.choice([0, 0, 1, 1, 2]))))
                   for j in range(rng.choice([0, 1, 1, 2]))]
            eps = ["e%d" % i] if rng.random() < 0.5 else []
            tv = [n for (n, _) in tps]
            pty = g.ty(2, tv, eps, decls)
            need = [n for n in tv if n not in tvars_of(pty, set())]
            parts = [pty] + [("tvar", n) for n in need]
            if eps and eps[0] not in tvars_of(pty, set()):
                parts.append(arr(g.ty(1, tv, [], decls), {eps[0]}, g.ty(1, tv, [], decls)))
            if len(parts) > 1:
                pty = ("prod", tuple(parts))
            ret = g.ty(2, tv, [], decls)
            x = g.name("p")
            P["_tvars"] = tv
            body = g.term([(f["name"], None) for f in P["fns"]] + [(x, pty)], ret, P, 3)
            P["_tvars"] = []
            f = {"name": "f%d" % i, "tps": tps, "eps": eps, "x": x, "pty": pty, "ret": ret,
                 "eff": set(), "body": body}
            res = lean.check(core_json(P, last_noasc=f))
            if not res["ok"]:
                continue
            # declared effect: what the body needs (visible labels and the effect variable)
            ft = res["type"]
            tb = list(reversed(fn_binders(f)))
            inner = ft
            for _ in fn_binders(f):
                inner = list(inner.values())[0]
                if isinstance(inner, list):
                    inner = inner[1]
            eff = set()
            for a in inner["arr"][1]:
                if isinstance(a, str):
                    if a in LABELS:
                        eff.add(a)
                else:
                    eff.add(tb[a])
            if rng.random() < 0.2:
                eff.add(rng.choice(LABELS))
            f["eff"] = eff
            P["fns"].append(f)
            P["_fns"].append(f)
            break
    ty = g.ty(2, [], [], decls)
    P["main"] = g.term([(f["name"], None) for f in P["fns"]], ty, P, 4)
    return P, g


# ---------------------------------------------------------------------------------------------
# Mutations

def subterms(t, path=()):
    """Yield (path, subterm) for every term position."""
    yield path, t
    k = t[0]
    kids = []
    if k == "lam":
        kids = [(3, t[3])]
    elif k in ("app", "eq", "lt"):
        kids = [(1, t[1]), (2, t[2])]
    elif k == "let":
        kids = [(2, t[2]), (3, t[3])]
    elif k == "if":
        kids = [(1, t[1]), (2, t[2]), (3, t[3])]
    elif k == "op":
        kids = [(2, t[2])]
    elif k == "proj":
        kids = [(1, t[1])]
    elif k == "call":
        kids = [(2, t[2])]
    elif k in ("tup", "rec"):
        idx = 1 if k == "tup" else 2
        for i, x in enumerate(t[idx]):
            yield from subterms(x, path + ((idx, i),))
        return
    for i, x in kids:
        yield from subterms(x, path + (i,))


def replace(t, path, new):
    if not path:
        return new
    p = path[0]
    l = list(t)
    if isinstance(p, tuple):
        idx, i = p
        xs = list(l[idx])
        xs[i] = replace(xs[i], path[1:], new)
        l[idx] = xs
    else:
        l[p] = replace(l[p], path[1:], new)
    return tuple(l)


def scope_at(t, path, env):
    """Variable names in scope at path (env: names in scope at the root)."""
    env = list(env)
    for p in path:
        k = t[0]
        if k == "lam" and p == 3:
            env.append(t[1])
        if k == "let" and p == 3:
            env.append(t[1])
        if isinstance(p, tuple):
            t = t[p[0]][p[1]]
        else:
            t = t[p]
    return env


def mutate(P, g, rng):
    """Apply one mutation; returns a description."""
    r = rng
    choices = ["subterm"] * 5 + ["lamty"] * 2
    if P["fns"]:
        choices += ["fneff", "fnbound", "fnsub"]
    c = r.choice(choices)
    tvars = []
    if c in ("fneff",):
        f = r.choice(P["fns"])
        if f["eff"]:
            x = r.choice(sorted(f["eff"]))
            f["eff"] = set(f["eff"]) - {x}
            return "drop %s from the effect of %s" % (x, f["name"])
        c = "subterm"
    if c == "fnbound":
        f = r.choice(P["fns"])
        if any(bs for (_, bs) in f["tps"]):
            i = r.choice([i for i, (_, bs) in enumerate(f["tps"]) if bs])
            n, bs = f["tps"][i]
            b = r.choice(bs)
            f["tps"][i] = (n, [x for x in bs if x != b])
            return "drop bound %s of %s in %s" % (b, n, f["name"])
        c = "subterm"
    owner = None
    if c == "fnsub":
        owner = r.choice(P["fns"])
        root = owner["body"]
        env0 = [f["name"] for f in P["fns"][:P["fns"].index(owner)]] + [owner["x"]]
        P["_tvars"] = [n for (n, _) in owner["tps"]]
        c = "subterm"
    else:
        root = P["main"]
        env0 = [f["name"] for f in P["fns"]]
        P["_tvars"] = []
    subs = list(subterms(root))
    path, old = r.choice(subs)
    if c == "lamty":
        lams = [(p, s) for (p, s) in subs if s[0] == "lam"]
        if lams:
            path, old = r.choice(lams)
            new = ("lam", old[1], g.ty(2, P["_tvars"], [], P["decls"]), old[3], old[4])
            desc = "change a parameter type"
        else:
            c = "subterm"
    if c == "subterm":
        scope = scope_at(root, path, env0)
        # a random term of a random type, in the scope of the position
        ctx = [(x, None) for x in scope]
        new = g.term(ctx, g.ty(2, P["_tvars"], [], P["decls"]), P, 2)
        if r.random() < 0.3 and scope:
            new = ("var", r.choice(scope))
        desc = "replace a subterm"
    newroot = replace(root, path, new)
    if owner is not None:
        owner["body"] = newroot
    else:
        P["main"] = newroot
    P["_tvars"] = []
    return desc


# ---------------------------------------------------------------------------------------------
# Classification

def wrong_type(t):
    return T("Bool") if t != T("Bool") else T("Int")


def judge(P, lean, rust):
    """Return (category, details)."""
    req = core_json(P)
    L = lean.check(req)
    if L["ok"]:
        try:
            ty = ty_from_json(L["type"], [])
        except ValueError:  # a ∀ type (a generic function as a value): no surface syntax
            R = rust.check(surface(P, ("open",)))
            return ("AGREE_ACCEPT" if R["ok"] else "LEAN_ACCEPTS_RUST_REJECTS"), {"lean": L, "rust": R}
        eff = set(x for x in L["effect"] if x in LABELS)
        R = rust.check(surface(P, ("typed", ty, eff)))
        if R["ok"] is None:
            return "RUST_CRASH", {"lean": L, "rust": R}
        if not R["ok"]:
            R2 = rust.check(surface(P, ("open",)))
            if R2["ok"]:
                return "LEAN_ACCEPTS_RUST_REJECTS_TYPE", {"lean": L, "rust": R}
            return "LEAN_ACCEPTS_RUST_REJECTS", {"lean": L, "rust": R2}
        for l in sorted(eff):
            R3 = rust.check(surface(P, ("typed", ty, eff - {l})))
            if R3["ok"]:
                return "RUST_MISSES_EFFECT", {"lean": L, "label": l}
        R4 = rust.check(surface(P, ("typed", wrong_type(ty), eff)))
        if R4["ok"]:
            return "RUST_ACCEPTS_WRONG_TYPE", {"lean": L, "wrong": s_ty(wrong_type(ty), P)}
        return "AGREE_ACCEPT", {}
    R = rust.check(surface(P, ("open",)))
    if R["ok"] is None:
        return "RUST_CRASH", {"lean": L, "rust": R}
    if not R["ok"]:
        return "AGREE_REJECT", {}
    why = L.get("why", "")
    if why == "LEAN_TIMEOUT":
        return "LEAN_TIMEOUT", {"lean": L}
    if L.get("relaxed"):
        return "EXPECTED_B6_COVARIANCE", {"lean": L}
    if "record field is not a value" in why:
        return "EXPECTED_RECORD_VALUE_RESTRICTION", {"lean": L}
    if why.startswith("cannot infer"):
        return "EXPECTED_CORE_CANNOT_INFER", {"lean": L}
    if "could not be decided within the depth limit" in why:
        return "EXPECTED_LEAN_BOUND_DEPTH_LIMIT", {"lean": L}
    # Known soundness bug (reported): the Rust checker decides Eq/Ord on a recursive generic
    # record or enum by its name, ignoring the arguments, so `R<Int>` is Eq while it holds an
    # `Option<R<Fn(Int) -> Int>>`, and `==` at an Eq type reaches functions (R006 at run time).
    if why.startswith("the type of `==` is not Eq") or why.startswith("the type of `<` is not Ord") \
            or why.startswith("a type argument does not have the required bound"):
        return "UNSOUND_RUST_BOUND", {"lean": L}
    # Known divergence (reported, not a documented extra): the Rust checker does not check the
    # latent effects of a function value against the written return type of a function
    # literal, `fn(x: A) -> (Fn(B) -> C) { fn(y: B) -> C { print(..) } }` is accepted. The value
    # keeps its real effect, so no effect escapes (see the report). Lean without the return
    # types of the literals that return functions accepts exactly this case.
    OPTS["drop_arrow_lam_ret"] = True
    try:
        L2 = lean.check(core_json(P))
    finally:
        OPTS.clear()
    if L2["ok"] or L2.get("relaxed"):
        return "KNOWN_RUST_LITERAL_RETURN_EFFECTS_UNCHECKED", {"lean": L}
    # Known soundness bug (reported): the Rust checker makes the type arguments of records and
    # enums covariant, also when a parameter occurs in an argument position, so a pure function
    # can perform an effect (caught at run time by R012 only). Lean's elaborator with covariant
    # record and enum arguments accepts exactly this case. It stays a SERIOUS category.
    # Before 0.9.18 the 26 cases of run-20261223-213706 here were none of them covariance:
    # Lean's elaborator took a record value's arguments from its fields only (fixed in
    # Elab.lean) and a literal's core type lacked Panic (fixed in tm_json). What lands here
    # now is a candidate for the real bug, and is to be minimized and checked by hand.
    if L.get("relaxed_named"):
        return "UNSOUND_RUST_RECORD_COVARIANCE", {"lean": L}
    return "UNEXPECTED_LEAN_REJECTS_RUST_ACCEPTS", {"lean": L}


SERIOUS = {"UNEXPECTED_LEAN_REJECTS_RUST_ACCEPTS", "RUST_MISSES_EFFECT", "RUST_ACCEPTS_WRONG_TYPE",
           "RUST_CRASH", "UNSOUND_RUST_RECORD_COVARIANCE", "UNSOUND_RUST_BOUND",
           "KNOWN_RUST_LITERAL_RETURN_EFFECTS_UNCHECKED"}


def copyP(P):
    import copy
    return copy.deepcopy(P)


def size(P):
    return sum(1 for _ in subterms(P["main"])) + sum(sum(1 for _ in subterms(f["body"])) for f in P["fns"])


def candidates(best):
    """Smaller programs, the biggest cuts first (lazily)."""
    for i in range(len(best["fns"])):
        Q = copyP(best)
        del Q["fns"][i]
        yield Q
    owners = [None] + list(range(len(best["fns"])))
    for o in owners:
        root = best["main"] if o is None else best["fns"][o]["body"]
        for path, s in list(subterms(root)):
            reps = [x for (_, x) in list(subterms(s))[1:]][:3]
            reps += [("unit",), ("int", 0), ("bool", True)]
            for rep in reps:
                if rep == s:
                    continue
                Q = copyP(best)
                nr = replace(root, path, rep)
                if o is None:
                    Q["main"] = nr
                else:
                    Q["fns"][o]["body"] = nr
                yield Q


def minimize(P, cat, lean, rust, seconds=60):
    """Greedy: keep any smaller program that stays in the same category."""
    best = copyP(P)
    t0 = time.time()
    changed = True
    while changed and time.time() - t0 < seconds:
        changed = False
        for Q in candidates(best):
            if time.time() - t0 > seconds:
                break
            if size(Q) >= size(best) and len(Q["fns"]) >= len(best["fns"]):
                continue
            try:
                c, _ = judge(Q, lean, rust)
            except Exception:
                continue
            if c == cat:
                best = Q
                changed = True
                break
    # drop unused declarations and primitives is not attempted: indices are shared
    return best


def show(P, cat, det):
    if cat.startswith("LEAN_ACCEPTS") or cat in ("AGREE_ACCEPT", "RUST_MISSES_EFFECT", "RUST_ACCEPTS_WRONG_TYPE"):
        L = det.get("lean") or {}
        if L.get("ok") and "tall" not in json.dumps(L["type"]) and "eall" not in json.dumps(L["type"]):
            ty = ty_from_json(L["type"], [])
            return surface(P, ("typed", ty, set(x for x in L["effect"] if x in LABELS)))
    return surface(P, ("open",))


def jsonable(P):
    def conv(x):
        if isinstance(x, (set, frozenset)):
            return sorted(x)
        if isinstance(x, tuple):
            return [conv(y) for y in x]
        if isinstance(x, list):
            return [conv(y) for y in x]
        if isinstance(x, dict):
            return {k: conv(v) for k, v in x.items() if not k.startswith("_")}
        return x
    return conv(P)


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        h.update(f.read())
    return h.hexdigest()


def main():
    sys.setrecursionlimit(20000)
    minutes = float(arg("--minutes", "10"))
    count = int(arg("--count", "0"))
    seed = int(arg("--seed", str(int(time.time()))))
    rbin = arg("--bin", newest_frozen())
    lbin = arg("--lean", os.path.join(ROOT, "proofs", ".lake", "build", "bin", "drics-core-check"))
    logdir = os.path.join(HERE, "logs")
    os.makedirs(logdir, exist_ok=True)
    logp = arg("--log", os.path.join(logdir, "run-%s.jsonl" % time.strftime("%Y%m%d-%H%M%S")))
    nomin = "--no-minimize" in sys.argv
    nshow = int(arg("--show", "3"))
    maxmin = int(arg("--max-minimize", "3"))  # minimize the first N of each serious category
    work = tempfile.mkdtemp(prefix="drics-diff-")
    lean = Lean(lbin)
    rust = Rust(rbin, work)
    log = open(logp, "a")
    start = {"start": time.strftime("%Y-%m-%dT%H:%M:%S"), "seed": seed, "rust": rbin,
             "rust_sha256": sha256(rbin), "lean": lbin, "lean_sha256": sha256(lbin)}
    log.write(json.dumps(start) + "\n")
    log.flush()
    print(json.dumps(start))
    counts = {}
    examples = {}
    t0 = time.time()
    i = 0
    while True:
        if count and i >= count:
            break
        if not count and time.time() - t0 > minutes * 60:
            break
        s = seed * 1000003 + i
        i += 1
        rng = random.Random(s)
        try:
            P, g = gen_program(rng, lean)
            desc = None
            if rng.random() < 0.6:
                desc = mutate(P, g, rng)
            cat, det = judge(P, lean, rust)
        except Exception as e:  # a driver bug: log it, go on
            cat, det, desc = "DRIVER_ERROR", {"error": repr(e)}, None
            P = None
        counts[cat] = counts.get(cat, 0) + 1
        if cat in ("AGREE_ACCEPT", "AGREE_REJECT"):
            continue
        entry = {"seed": s, "category": cat, "mutation": desc, "details": det}
        if P is not None:
            entry["surface"] = show(P, cat, det)
            entry["core"] = core_json(P)
            if cat in SERIOUS and not nomin and len(examples.get(cat, [])) < maxmin:
                M = minimize(P, cat, lean, rust)
                c2, d2 = judge(M, lean, rust)
                entry["minimized_surface"] = show(M, c2, d2)
                entry["minimized_core"] = core_json(M)
                entry["minimized_details"] = d2
        log.write(json.dumps(entry, default=str) + "\n")
        log.flush()
        examples.setdefault(cat, []).append(entry)
    summary = {"end": time.strftime("%Y-%m-%dT%H:%M:%S"), "programs": i, "seconds": round(time.time() - t0),
               "rust_checks": rust.n, "counts": counts}
    log.write(json.dumps(summary) + "\n")
    log.close()
    print(json.dumps(summary, indent=1))
    for cat, es in sorted(examples.items()):
        print("\n=== %s (%d)" % (cat, len(es)))
        for e in es[:nshow]:
            print("-- seed %d, mutation: %s" % (e["seed"], e["mutation"]))
            print(e.get("minimized_surface") or e.get("surface") or "")
            d = e.get("minimized_details") or e["details"]
            print("   details:", json.dumps(d)[:600])
    print("\nlog:", logp)


if __name__ == "__main__":
    main()
