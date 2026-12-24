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

_INT = 0
_BOOL = 1


class _Types:
    """Hash-consed types: structurally equal types get the same integer id."""

    def __init__(self) -> None:
        self.parts = [None, None]  # id -> (arg id, result id) for functions
        self.funs = {}  # (arg id, result id) -> id
        self.memo = {}  # id(Ty object) -> type id (objects outlive the call)

    def fun(self, a: int, b: int) -> int:
        key = (a, b)
        r = self.funs.get(key)
        if r is None:
            r = len(self.parts)
            self.parts.append(key)
            self.funs[key] = r
        return r

    def intern(self, ty: Ty) -> int:
        memo = self.memo
        stack = [ty]
        while stack:
            cur = stack[-1]
            if id(cur) in memo:
                stack.pop()
            elif isinstance(cur, TInt):
                memo[id(cur)] = _INT
                stack.pop()
            elif isinstance(cur, TBool):
                memo[id(cur)] = _BOOL
                stack.pop()
            else:
                a = memo.get(id(cur.arg))
                b = memo.get(id(cur.result))
                if a is not None and b is not None:
                    memo[id(cur)] = self.fun(a, b)
                    stack.pop()
                else:
                    if b is None:
                        stack.append(cur.result)
                    if a is None:
                        stack.append(cur.arg)
        return memo[id(ty)]

    def show(self, ty: int) -> str:
        out = []
        stack = [ty]
        while stack:
            cur = stack.pop()
            if isinstance(cur, str):
                out.append(cur)
            elif cur == _INT:
                out.append("Int")
            elif cur == _BOOL:
                out.append("Bool")
            else:
                a, b = self.parts[cur]
                stack.append(b)
                if a > _BOOL:
                    stack.append(") -> ")
                    stack.append(a)
                    stack.append("(")
                else:
                    stack.append(" -> ")
                    stack.append(a)
        return "".join(out)


_EVAL = 0  # check a term, pushing its type on the value stack
_RULE = 1  # sub-terms are done: apply the term's own rule
_BIND = 2  # a Let's value is done: bind it and check the body


def type_of(t: Term) -> str:  # raises ValueError on error
    types = _Types()
    show = types.show
    env = {}  # name -> stack of type ids, innermost last
    vals = []
    work = [(_EVAL, t)]

    while work:
        op, e = work.pop()

        if op == _EVAL:
            if isinstance(e, Lit):
                vals.append(_INT)
            elif isinstance(e, BoolLit):
                vals.append(_BOOL)
            elif isinstance(e, Var):
                bound = env.get(e.name)
                if not bound:
                    raise ValueError(f"unbound variable: {e.name}")
                vals.append(bound[-1])
            elif isinstance(e, (Add, Eq)):
                work.append((_RULE, e))
                work.append((_EVAL, e.right))
                work.append((_EVAL, e.left))
            elif isinstance(e, If):
                work.append((_RULE, e))
                work.append((_EVAL, e.orelse))
                work.append((_EVAL, e.then))
                work.append((_EVAL, e.cond))
            elif isinstance(e, Lam):
                env.setdefault(e.param, []).append(types.intern(e.ty))
                work.append((_RULE, e))
                work.append((_EVAL, e.body))
            elif isinstance(e, App):
                work.append((_RULE, e))
                work.append((_EVAL, e.arg))
                work.append((_EVAL, e.fn))
            elif isinstance(e, Let):
                work.append((_BIND, e))
                work.append((_EVAL, e.value))
            else:
                raise TypeError(f"not a term: {type(e).__name__}")

        elif op == _BIND:
            env.setdefault(e.name, []).append(vals.pop())
            work.append((_RULE, e))
            work.append((_EVAL, e.body))

        elif isinstance(e, Add):
            b = vals.pop()
            a = vals.pop()
            if a != _INT:
                raise ValueError(f"Add expects Int, got {show(a)}")
            if b != _INT:
                raise ValueError(f"Add expects Int, got {show(b)}")
            vals.append(_INT)

        elif isinstance(e, Eq):
            b = vals.pop()
            a = vals.pop()
            if a != b:
                raise ValueError(f"Eq operands differ: {show(a)} vs {show(b)}")
            if a > _BOOL:
                raise ValueError(f"Eq cannot compare functions: {show(a)}")
            vals.append(_BOOL)

        elif isinstance(e, If):
            y = vals.pop()
            x = vals.pop()
            c = vals.pop()
            if c != _BOOL:
                raise ValueError(f"If condition must be Bool, got {show(c)}")
            if x != y:
                raise ValueError(f"If branches differ: {show(x)} vs {show(y)}")
            vals.append(x)

        elif isinstance(e, Lam):
            param = env[e.param].pop()
            vals.append(types.fun(param, vals.pop()))

        elif isinstance(e, App):
            a = vals.pop()
            f = vals.pop()
            if f <= _BOOL:
                raise ValueError(f"cannot apply a value of type {show(f)}")
            p, r = types.parts[f]
            if a != p:
                raise ValueError(
                    f"argument mismatch: expected {show(p)}, got {show(a)}"
                )
            vals.append(r)

        else:  # Let: the body's type is already on the value stack
            env[e.name].pop()

    return show(vals.pop())


if __name__ == "__main__":
    assert type_of(Lam('x', TInt(), Add(Var('x'), Lit(1)))) == 'Int -> Int'
    assert type_of(
        App(
            Lam('f', TFun(TInt(), TInt()), App(Var('f'), Lit(2))),
            Lam('y', TInt(), Var('y')),
        )
    ) == 'Int'
    assert type_of(
        Lam('f', TFun(TInt(), TInt()), Lam('x', TInt(), Eq(Var('x'), Lit(1))))
    ) == '(Int -> Int) -> Int -> Bool'
    try:
        type_of(If(Lit(1), Lit(2), Lit(3)))
    except ValueError as err:
        assert str(err) == 'If condition must be Bool, got Int'
    else:
        raise AssertionError("expected ValueError")
    deep = Lit(0)
    for _ in range(100000):
        deep = Add(deep, Lit(1))
    assert type_of(deep) == 'Int'
    print("ok")
