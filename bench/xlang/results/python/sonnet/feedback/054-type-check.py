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

_VISIT = 0
_APPLY = 1
_BIND = 2
_UNBIND = 3


def type_of(t: Term) -> str:  # raises ValueError on error
    # Types are hash-consed to integers, so equality is O(1) and never recurses.
    # funs[i] is None for base types, else (argument id, result id).
    funs: list = [None, None]
    interned: dict = {}
    converted: dict = {}  # id of an annotation object -> type id

    def arrow(a: int, r: int) -> int:
        key = (a, r)
        found = interned.get(key)
        if found is None:
            found = interned[key] = len(funs)
            funs.append(key)
        return found

    def intern(ty: Ty) -> int:
        todo = [ty]
        while todo:
            cur = todo[-1]
            if id(cur) in converted:
                todo.pop()
            elif isinstance(cur, TFun):
                a = converted.get(id(cur.arg))
                r = converted.get(id(cur.result))
                if a is None:
                    todo.append(cur.arg)
                if r is None:
                    todo.append(cur.result)
                if a is not None and r is not None:
                    converted[id(cur)] = arrow(a, r)
                    todo.pop()
            else:
                converted[id(cur)] = _INT if isinstance(cur, TInt) else _BOOL
                todo.pop()
        return converted[id(ty)]

    def show(ty: int) -> str:
        parts: list = []
        todo: list = [ty]
        while todo:
            cur = todo.pop()
            if isinstance(cur, str):
                parts.append(cur)
            elif cur == _INT:
                parts.append("Int")
            elif cur == _BOOL:
                parts.append("Bool")
            else:
                a, r = funs[cur]
                todo.append(r)
                todo.append(" -> ")
                if funs[a] is None:
                    todo.append(a)
                else:
                    todo.extend((")", a, "("))
        return "".join(parts)

    env: dict = {}  # name -> stack of type ids
    values: list = []  # types of checked sub-terms
    work: list = [(_VISIT, t)]

    while work:
        op, node = work.pop()

        if op == _VISIT:
            if isinstance(node, Lit):
                values.append(_INT)
            elif isinstance(node, BoolLit):
                values.append(_BOOL)
            elif isinstance(node, Var):
                bound = env.get(node.name)
                if not bound:
                    raise ValueError(f"unbound variable: {node.name}")
                values.append(bound[-1])
            elif isinstance(node, (Add, Eq)):
                work.extend(((_APPLY, node), (_VISIT, node.right), (_VISIT, node.left)))
            elif isinstance(node, If):
                work.extend((
                    (_APPLY, node),
                    (_VISIT, node.orelse),
                    (_VISIT, node.then),
                    (_VISIT, node.cond),
                ))
            elif isinstance(node, App):
                work.extend(((_APPLY, node), (_VISIT, node.arg), (_VISIT, node.fn)))
            elif isinstance(node, Lam):
                param = intern(node.ty)
                env.setdefault(node.param, []).append(param)
                work.extend(((_APPLY, node), (_UNBIND, node.param), (_VISIT, node.body)))
            else:  # Let
                work.extend(((_BIND, node), (_VISIT, node.value)))

        elif op == _BIND:
            env.setdefault(node.name, []).append(values.pop())
            work.extend(((_UNBIND, node.name), (_VISIT, node.body)))

        elif op == _UNBIND:
            env[node].pop()

        elif isinstance(node, Add):
            right = values.pop()
            left = values.pop()
            for side in (left, right):
                if side != _INT:
                    raise ValueError(f"Add expects Int, got {show(side)}")
            values.append(_INT)

        elif isinstance(node, Eq):
            right = values.pop()
            left = values.pop()
            if left != right:
                raise ValueError(f"Eq operands differ: {show(left)} vs {show(right)}")
            if funs[left] is not None:
                raise ValueError(f"Eq cannot compare functions: {show(left)}")
            values.append(_BOOL)

        elif isinstance(node, If):
            orelse = values.pop()
            then = values.pop()
            cond = values.pop()
            if cond != _BOOL:
                raise ValueError(f"If condition must be Bool, got {show(cond)}")
            if then != orelse:
                raise ValueError(f"If branches differ: {show(then)} vs {show(orelse)}")
            values.append(then)

        elif isinstance(node, App):
            arg = values.pop()
            fn = values.pop()
            signature = funs[fn]
            if signature is None:
                raise ValueError(f"cannot apply a value of type {show(fn)}")
            param, result = signature
            if param != arg:
                raise ValueError(
                    f"argument mismatch: expected {show(param)}, got {show(arg)}"
                )
            values.append(result)

        else:  # Lam
            values.append(arrow(intern(node.ty), values.pop()))

    return show(values[0])
