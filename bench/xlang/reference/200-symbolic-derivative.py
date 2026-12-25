from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Num:
    value: int


@dataclass
class Var:
    name: str


@dataclass
class Add:
    left: Expr
    right: Expr


@dataclass
class Mul:
    left: Expr
    right: Expr


@dataclass
class Pow:
    base: Expr
    exp: int


Expr = Num | Var | Add | Mul | Pow


def derive(e: Expr, v: str) -> Expr:
    if isinstance(e, Num):
        return Num(0)
    if isinstance(e, Var):
        return Num(1 if e.name == v else 0)
    if isinstance(e, Add):
        return Add(derive(e.left, v), derive(e.right, v))
    if isinstance(e, Mul):
        return Add(Mul(derive(e.left, v), e.right), Mul(e.left, derive(e.right, v)))
    return Mul(Mul(Num(e.exp), Pow(e.base, e.exp - 1)), derive(e.base, v))


def simplify(e: Expr) -> Expr:
    if isinstance(e, Add):
        a, b = simplify(e.left), simplify(e.right)
        if isinstance(a, Num) and isinstance(b, Num):
            return Num(a.value + b.value)
        if a == Num(0):
            return b
        if b == Num(0):
            return a
        return Add(a, b)
    if isinstance(e, Mul):
        a, b = simplify(e.left), simplify(e.right)
        if isinstance(a, Num) and isinstance(b, Num):
            return Num(a.value * b.value)
        if a == Num(0) or b == Num(0):
            return Num(0)
        if a == Num(1):
            return b
        if b == Num(1):
            return a
        return Mul(a, b)
    if isinstance(e, Pow):
        a = simplify(e.base)
        if e.exp == 0:
            return Num(1)
        if e.exp == 1:
            return a
        if isinstance(a, Num) and e.exp > 0:
            return Num(a.value ** e.exp)
        return Pow(a, e.exp)
    return e


def _prec(e):
    if isinstance(e, Add):
        return 1
    if isinstance(e, Mul):
        return 2
    if isinstance(e, Pow):
        return 3
    if isinstance(e, Num) and e.value < 0:
        return 0
    return 4


def _wrap(e, p):
    s = to_text(e)
    return "(" + s + ")" if _prec(e) < p else s


def to_text(e: Expr) -> str:
    if isinstance(e, Num):
        return str(e.value)
    if isinstance(e, Var):
        return e.name
    if isinstance(e, Add):
        return _wrap(e.left, 1) + " + " + _wrap(e.right, 2)
    if isinstance(e, Mul):
        return _wrap(e.left, 2) + " * " + _wrap(e.right, 3)
    return _wrap(e.base, 4) + "^" + str(e.exp)


def derivative_text(e: Expr, v: str) -> str:
    return to_text(simplify(derive(e, v)))
