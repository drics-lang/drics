from __future__ import annotations

from dataclasses import dataclass
from typing import Union


@dataclass
class Num:
    n: int


@dataclass
class Var:
    name: str


@dataclass
class Add:
    left: Expr
    right: Expr


@dataclass
class Sub:
    left: Expr
    right: Expr


@dataclass
class Mul:
    left: Expr
    right: Expr


@dataclass
class Div:
    left: Expr
    right: Expr


@dataclass
class Let:
    name: str
    value: Expr
    body: Expr


Expr = Union[Num, Var, Add, Sub, Mul, Div, Let]

# Kinds of pending work on the explicit stack.
_EVAL = 0    # evaluate an expression and push its value
_APPLY = 1   # pop two values and apply a binary operator
_BIND = 2    # pop a Let's value, bind it, then evaluate the body
_UNBIND = 3  # leave a Let's body


def _div_trunc(a: int, b: int) -> int:
    if b == 0:
        raise ValueError("division by zero")
    q = abs(a) // abs(b)
    return -q if (a < 0) != (b < 0) else q


def _apply(op: type, a: int, b: int) -> int:
    if op is Add:
        return a + b
    if op is Sub:
        return a - b
    if op is Mul:
        return a * b
    return _div_trunc(a, b)


def eval_expr(e: Expr) -> int:  # raises ValueError on error
    # An explicit stack is used so deep trees do not hit the recursion limit.
    work: list = [(_EVAL, e)]
    values: list = []
    env: dict = {}  # name -> stack of values, innermost binding last

    while work:
        kind, item = work.pop()
        if kind == _EVAL:
            if isinstance(item, Num):
                values.append(item.n)
            elif isinstance(item, Var):
                bound = env.get(item.name)
                if not bound:
                    raise ValueError(f"unbound variable: {item.name}")
                values.append(bound[-1])
            elif isinstance(item, (Add, Sub, Mul, Div)):
                work.append((_APPLY, type(item)))
                work.append((_EVAL, item.right))
                work.append((_EVAL, item.left))
            elif isinstance(item, Let):
                work.append((_BIND, item))
                work.append((_EVAL, item.value))
            else:
                raise TypeError(f"not an expression: {item!r}")
        elif kind == _APPLY:
            right = values.pop()
            left = values.pop()
            values.append(_apply(item, left, right))
        elif kind == _BIND:
            env.setdefault(item.name, []).append(values.pop())
            work.append((_UNBIND, item.name))
            work.append((_EVAL, item.body))
        else:  # _UNBIND
            env[item].pop()

    return values.pop()


if __name__ == "__main__":
    def _error(expr: Expr) -> str:
        try:
            eval_expr(expr)
        except ValueError as exc:
            return str(exc)
        raise AssertionError("expected ValueError")

    assert eval_expr(Add(Num(2), Mul(Num(3), Num(4)))) == 14
    assert eval_expr(Let("x", Num(5), Add(Var("x"), Var("x")))) == 10
    assert eval_expr(Div(Num(-7), Num(2))) == -3
    assert eval_expr(Div(Num(7), Num(-2))) == -3
    assert eval_expr(Div(Num(-7), Num(-2))) == 3
    assert _error(Div(Num(1), Num(0))) == "division by zero"
    assert _error(Let("x", Var("x"), Num(1))) == "unbound variable: x"
    assert _error(Add(Let("x", Num(1), Var("x")), Var("x"))) == "unbound variable: x"
    assert _error(Div(Var("a"), Num(0))) == "unbound variable: a"
    assert _error(Let("x", Div(Num(1), Num(0)), Num(1))) == "division by zero"
    # Shadowing, with the outer binding restored afterwards.
    assert eval_expr(
        Let("x", Num(1),
            Add(Let("x", Add(Var("x"), Num(1)), Var("x")), Var("x")))
    ) == 3
    deep: Expr = Num(0)
    for _ in range(50000):
        deep = Add(deep, Num(1))
    assert eval_expr(deep) == 50000
    print("ok")
