from __future__ import annotations

from dataclasses import dataclass


@dataclass
class TInt:
    pass


@dataclass
class TBool:
    pass


@dataclass
class TFun:
    arg: Ty
    result: Ty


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
    left: Term
    right: Term


@dataclass
class Eq:
    left: Term
    right: Term


@dataclass
class If:
    cond: Term
    then: Term
    orelse: Term


@dataclass
class Lam:
    param: str
    ty: Ty
    body: Term


@dataclass
class App:
    fn: Term
    arg: Term


@dataclass
class Let:
    name: str
    value: Term
    body: Term


Term = Lit | BoolLit | Var | Add | Eq | If | Lam | App | Let


def _show(ty) -> str:
    parts = []
    while isinstance(ty, TFun):
        left = _show(ty.arg)
        if isinstance(ty.arg, TFun):
            left = "(" + left + ")"
        parts.append(left)
        ty = ty.result
    parts.append("Int" if isinstance(ty, TInt) else "Bool")
    return " -> ".join(parts)


def _lookup(env, name):
    # env is a linked list of (name, type, parent) tuples, or None
    while env is not None:
        if env[0] == name:
            return env[1]
        env = env[2]
    return None


def type_of(t: Term) -> str:  # raises ValueError on error
    # Iterative evaluation (explicit stacks) to handle deeply nested terms.
    work = [("eval", t, None)]
    vals = []
    while work:
        kind, node, env = work.pop()

        if kind == "eval":
            if isinstance(node, Lit):
                vals.append(TInt())
            elif isinstance(node, BoolLit):
                vals.append(TBool())
            elif isinstance(node, Var):
                ty = _lookup(env, node.name)
                if ty is None:
                    raise ValueError(f"unbound variable: {node.name}")
                vals.append(ty)
            elif isinstance(node, Add):
                work.append(("add", node, None))
                work.append(("eval", node.right, env))
                work.append(("eval", node.left, env))
            elif isinstance(node, Eq):
                work.append(("eq", node, None))
                work.append(("eval", node.right, env))
                work.append(("eval", node.left, env))
            elif isinstance(node, If):
                work.append(("if", node, None))
                work.append(("eval", node.orelse, env))
                work.append(("eval", node.then, env))
                work.append(("eval", node.cond, env))
            elif isinstance(node, Lam):
                work.append(("lam", node, None))
                work.append(("eval", node.body, (node.param, node.ty, env)))
            elif isinstance(node, App):
                work.append(("app", node, None))
                work.append(("eval", node.arg, env))
                work.append(("eval", node.fn, env))
            elif isinstance(node, Let):
                work.append(("let", node, env))
                work.append(("eval", node.value, env))
            else:
                raise ValueError(f"unknown term: {node!r}")

        elif kind == "add":
            b = vals.pop()
            a = vals.pop()
            if not isinstance(a, TInt):
                raise ValueError(f"Add expects Int, got {_show(a)}")
            if not isinstance(b, TInt):
                raise ValueError(f"Add expects Int, got {_show(b)}")
            vals.append(TInt())

        elif kind == "eq":
            b = vals.pop()
            a = vals.pop()
            if a != b:
                raise ValueError(f"Eq operands differ: {_show(a)} vs {_show(b)}")
            if isinstance(a, TFun):
                raise ValueError(f"Eq cannot compare functions: {_show(a)}")
            vals.append(TBool())

        elif kind == "if":
            yt = vals.pop()
            xt = vals.pop()
            ct = vals.pop()
            if not isinstance(ct, TBool):
                raise ValueError(f"If condition must be Bool, got {_show(ct)}")
            if xt != yt:
                raise ValueError(f"If branches differ: {_show(xt)} vs {_show(yt)}")
            vals.append(xt)

        elif kind == "lam":
            bt = vals.pop()
            vals.append(TFun(node.ty, bt))

        elif kind == "app":
            a = vals.pop()
            f = vals.pop()
            if not isinstance(f, TFun):
                raise ValueError(f"cannot apply a value of type {_show(f)}")
            if f.arg != a:
                raise ValueError(
                    f"argument mismatch: expected {_show(f.arg)}, got {_show(a)}"
                )
            vals.append(f.result)

        elif kind == "let":
            vt = vals.pop()
            work.append(("eval", node.body, (node.name, vt, env)))

    return _show(vals.pop())


if __name__ == "__main__":
    assert type_of(Lam('x', TInt(), Add(Var('x'), Lit(1)))) == 'Int -> Int'
    assert type_of(
        App(Lam('f', TFun(TInt(), TInt()), App(Var('f'), Lit(2))),
            Lam('y', TInt(), Var('y')))
    ) == 'Int'
    assert type_of(Lam('f', TFun(TFun(TInt(), TInt()), TInt()), Lit(0))) == \
        '(Int -> Int) -> Int -> Int'
    assert type_of(Lam('a', TInt(), Lam('b', TInt(), Eq(Var('a'), Var('b'))))) == \
        'Int -> Int -> Bool'
    try:
        type_of(If(Lit(1), Lit(2), Lit(3)))
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == 'If condition must be Bool, got Int'
    try:
        type_of(Var('z'))
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == 'unbound variable: z'
    try:
        type_of(Eq(Lam('x', TInt(), Var('x')), Lam('x', TInt(), Var('x'))))
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == 'Eq cannot compare functions: Int -> Int'
    print("all tests passed")
