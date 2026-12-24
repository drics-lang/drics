from dataclasses import dataclass


@dataclass
class TInt:
    pass

@dataclass
class TBool:
    pass

@dataclass
class TFun:
    arg: "Ty"
    result: "Ty"

Ty = TInt | TBool | TFun

@dataclass
class Lit:
    n: int

@dataclass
class BoolLit:
    b: bool

@dataclass
class Var:
    name: str

@dataclass
class Add:
    left: "Term"
    right: "Term"

@dataclass
class Eq:
    left: "Term"
    right: "Term"

@dataclass
class If:
    cond: "Term"
    then: "Term"
    orelse: "Term"

@dataclass
class Lam:
    param: str
    ty: Ty
    body: "Term"

@dataclass
class App:
    fn: "Term"
    arg: "Term"

@dataclass
class Let:
    name: str
    value: "Term"
    body: "Term"

Term = Lit | BoolLit | Var | Add | Eq | If | Lam | App | Let


def show(t):
    if isinstance(t, TInt):
        return "Int"
    if isinstance(t, TBool):
        return "Bool"
    a = show(t.arg)
    if isinstance(t.arg, TFun):
        a = "(" + a + ")"
    return a + " -> " + show(t.result)


def _ty(t, env):
    if isinstance(t, Lit):
        return TInt()
    if isinstance(t, BoolLit):
        return TBool()
    if isinstance(t, Var):
        if t.name not in env:
            raise ValueError("unbound variable: " + t.name)
        return env[t.name]
    if isinstance(t, Add):
        a, b = _ty(t.left, env), _ty(t.right, env)
        for x in (a, b):
            if x != TInt():
                raise ValueError("Add expects Int, got " + show(x))
        return TInt()
    if isinstance(t, Eq):
        a, b = _ty(t.left, env), _ty(t.right, env)
        if a != b:
            raise ValueError(f"Eq operands differ: {show(a)} vs {show(b)}")
        if isinstance(a, TFun):
            raise ValueError("Eq cannot compare functions: " + show(a))
        return TBool()
    if isinstance(t, If):
        c, x, y = _ty(t.cond, env), _ty(t.then, env), _ty(t.orelse, env)
        if c != TBool():
            raise ValueError("If condition must be Bool, got " + show(c))
        if x != y:
            raise ValueError(f"If branches differ: {show(x)} vs {show(y)}")
        return x
    if isinstance(t, Lam):
        return TFun(t.ty, _ty(t.body, {**env, t.param: t.ty}))
    if isinstance(t, App):
        f, a = _ty(t.fn, env), _ty(t.arg, env)
        if not isinstance(f, TFun):
            raise ValueError("cannot apply a value of type " + show(f))
        if f.arg != a:
            raise ValueError(f"argument mismatch: expected {show(f.arg)}, got {show(a)}")
        return f.result
    v = _ty(t.value, env)
    return _ty(t.body, {**env, t.name: v})


def type_of(t: Term) -> str:
    return show(_ty(t, {}))
