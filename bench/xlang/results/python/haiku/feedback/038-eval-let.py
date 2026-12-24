from __future__ import annotations

from dataclasses import dataclass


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


Expr = Num | Var | Add | Sub | Mul | Div | Let


def _div(a: int, b: int) -> int:
    if b == 0:
        raise ValueError("division by zero")
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def _eval(e: Expr, env: dict) -> int:
    if isinstance(e, Num):
        return e.n
    if isinstance(e, Var):
        if e.name in env:
            return env[e.name]
        raise ValueError(f"unbound variable: {e.name}")
    if isinstance(e, Let):
        v = _eval(e.value, env)
        inner = dict(env)
        inner[e.name] = v
        return _eval(e.body, inner)
    if isinstance(e, (Add, Sub, Mul, Div)):
        left = _eval(e.left, env)
        right = _eval(e.right, env)
        if isinstance(e, Add):
            return left + right
        if isinstance(e, Sub):
            return left - right
        if isinstance(e, Mul):
            return left * right
        return _div(left, right)
    raise ValueError("unknown expression")


def eval_expr(e: Expr) -> int:  # raises ValueError on error
    return _eval(e, {})


if __name__ == "__main__":
    assert eval_expr(Add(Num(2), Mul(Num(3), Num(4)))) == 14
    assert eval_expr(Let('x', Num(5), Add(Var('x'), Var('x')))) == 10
    assert eval_expr(Div(Num(-7), Num(2))) == -3
    assert eval_expr(Div(Num(7), Num(-2))) == -3
    assert eval_expr(Div(Num(-7), Num(-2))) == 3
    assert eval_expr(Let('x', Num(1), Let('x', Num(2), Var('x')))) == 2
    assert eval_expr(Let('x', Num(1), Add(Let('x', Num(2), Var('x')), Var('x')))) == 3
    assert eval_expr(Let('x', Num(1), Num(7))) == 7

    for bad, msg in [
        (Div(Num(1), Num(0)), "division by zero"),
        (Var('y'), "unbound variable: y"),
        (Let('x', Num(1), Var('y')), "unbound variable: y"),
        (Let('x', Var('z'), Div(Num(1), Num(0))), "unbound variable: z"),
    ]:
        try:
            eval_expr(bad)
        except ValueError as exc:
            assert str(exc) == msg, (str(exc), msg)
        else:
            raise AssertionError("expected ValueError")
