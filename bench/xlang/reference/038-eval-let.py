from dataclasses import dataclass


@dataclass
class Num:
    n: int

@dataclass
class Var:
    name: str

@dataclass
class Add:
    left: "Expr"
    right: "Expr"

@dataclass
class Sub:
    left: "Expr"
    right: "Expr"

@dataclass
class Mul:
    left: "Expr"
    right: "Expr"

@dataclass
class Div:
    left: "Expr"
    right: "Expr"

@dataclass
class Let:
    name: str
    value: "Expr"
    body: "Expr"

Expr = Num | Var | Add | Sub | Mul | Div | Let


def eval_expr(e: Expr, env: dict | None = None) -> int:
    env = env or {}
    if isinstance(e, Num):
        return e.n
    if isinstance(e, Var):
        if e.name not in env:
            raise ValueError("unbound variable: " + e.name)
        return env[e.name]
    if isinstance(e, Let):
        v = eval_expr(e.value, env)
        return eval_expr(e.body, {**env, e.name: v})
    a, b = eval_expr(e.left, env), eval_expr(e.right, env)
    if isinstance(e, Add):
        return a + b
    if isinstance(e, Sub):
        return a - b
    if isinstance(e, Mul):
        return a * b
    if b == 0:
        raise ValueError("division by zero")
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q
