from dataclasses import dataclass


@dataclass
class Push:
    n: int


@dataclass
class Pop:
    pass


@dataclass
class Add:
    pass


@dataclass
class Sub:
    pass


@dataclass
class Mul:
    pass


@dataclass
class Div:
    pass


@dataclass
class Mod:
    pass


@dataclass
class Dup:
    pass


@dataclass
class Swap:
    pass


@dataclass
class Over:
    pass


@dataclass
class Jump:
    target: int


@dataclass
class JumpIfZero:
    target: int


@dataclass
class Call:
    target: int


@dataclass
class Ret:
    pass


@dataclass
class Halt:
    pass


Instr = (Push | Pop | Add | Sub | Mul | Div | Mod | Dup | Swap | Over
         | Jump | JumpIfZero | Call | Ret | Halt)

_STEP_LIMIT = 100000


def _trunc_div(a: int, b: int) -> int:
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def _trunc_mod(a: int, b: int) -> int:
    return a - b * _trunc_div(a, b)


def run(program: list[Instr]) -> list[int]:  # raises ValueError on error
    stack: list[int] = []
    calls: list[int] = []
    pc = 0
    steps = 0
    n = len(program)

    while pc != n:
        if steps >= _STEP_LIMIT:
            raise ValueError("step limit exceeded")

        ins = program[pc]
        i = pc
        steps += 1

        def need(k: int) -> None:
            if len(stack) < k:
                raise ValueError(f"stack underflow at {i}")

        def check(t: int) -> None:
            if not (0 <= t <= n):
                raise ValueError(f"bad jump target {t} at {i}")

        if isinstance(ins, Push):
            stack.append(ins.n)
            pc += 1
        elif isinstance(ins, Pop):
            need(1)
            stack.pop()
            pc += 1
        elif isinstance(ins, (Add, Sub, Mul, Div, Mod)):
            need(2)
            b = stack.pop()
            a = stack.pop()
            if isinstance(ins, Add):
                r = a + b
            elif isinstance(ins, Sub):
                r = a - b
            elif isinstance(ins, Mul):
                r = a * b
            else:
                if b == 0:
                    raise ValueError(f"division by zero at {i}")
                r = _trunc_div(a, b) if isinstance(ins, Div) else _trunc_mod(a, b)
            stack.append(r)
            pc += 1
        elif isinstance(ins, Dup):
            need(1)
            stack.append(stack[-1])
            pc += 1
        elif isinstance(ins, Over):
            need(2)
            stack.append(stack[-2])
            pc += 1
        elif isinstance(ins, Swap):
            need(2)
            stack[-1], stack[-2] = stack[-2], stack[-1]
            pc += 1
        elif isinstance(ins, Jump):
            check(ins.target)
            pc = ins.target
        elif isinstance(ins, JumpIfZero):
            need(1)
            v = stack.pop()
            check(ins.target)
            pc = ins.target if v == 0 else pc + 1
        elif isinstance(ins, Call):
            check(ins.target)
            calls.append(pc + 1)
            pc = ins.target
        elif isinstance(ins, Ret):
            if not calls:
                raise ValueError(f"return without call at {i}")
            pc = calls.pop()
        elif isinstance(ins, Halt):
            return list(stack)
        else:
            raise ValueError(f"unknown instruction at {i}")

    return list(stack)


if __name__ == "__main__":
    assert run([Push(6), Push(7), Mul(), Push(2), Sub()]) == [40]
    try:
        run([Push(1), Push(0), Div()])
        raise AssertionError("expected error")
    except ValueError as e:
        assert str(e) == "division by zero at 2"
    assert run([Push(0), Push(10), Dup(), JumpIfZero(11), Swap(), Over(),
                Add(), Swap(), Push(1), Sub(), Jump(2), Pop()]) == [55]
    assert run([Push(-7), Push(2), Div()]) == [-3]
    assert run([Push(-7), Push(2), Mod()]) == [-1]
    assert run([Push(7), Push(-2), Mod()]) == [1]
    print("all tests passed")
