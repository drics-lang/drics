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


def _apply(kind: type, a: int, b: int) -> int:
    if kind is Add:
        return a + b
    if kind is Sub:
        return a - b
    if kind is Mul:
        return a * b
    if b == 0:
        raise ValueError("division by zero")
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def eval_expr(e: Expr) -> int:  # raises ValueError on error
    # An explicit stack avoids hitting the recursion limit on deep trees.
    tasks: list = [("eval", e)]
    values: list[int] = []
    env: dict[str, list[int]] = {}

    while tasks:
        action, item = tasks.pop()
        if action == "eval":
            if isinstance(item, Num):
                values.append(item.n)
            elif isinstance(item, Var):
                bound = env.get(item.name)
                if not bound:
                    raise ValueError(f"unbound variable: {item.name}")
                values.append(bound[-1])
            elif isinstance(item, Let):
                tasks.append(("bind", item))
                tasks.append(("eval", item.value))
            else:
                tasks.append(("apply", type(item)))
                tasks.append(("eval", item.right))
                tasks.append(("eval", item.left))
        elif action == "bind":
            env.setdefault(item.name, []).append(values.pop())
            tasks.append(("unbind", item.name))
            tasks.append(("eval", item.body))
        elif action == "unbind":
            env[item].pop()
        else:
            b = values.pop()
            a = values.pop()
            values.append(_apply(item, a, b))

    return values.pop()
