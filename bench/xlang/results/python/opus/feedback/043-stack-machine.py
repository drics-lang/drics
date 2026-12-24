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


Instr = (
    Push | Pop | Add | Sub | Mul | Div | Mod | Dup | Swap | Over
    | Jump | JumpIfZero | Call | Ret | Halt
)

_STEP_LIMIT = 100000


def _required(ins: Instr) -> int:
    """Number of values the instruction needs on the stack."""
    if isinstance(ins, (Pop, Dup, JumpIfZero)):
        return 1
    if isinstance(ins, (Add, Sub, Mul, Div, Mod, Swap, Over)):
        return 2
    return 0


def _trunc_div(a: int, b: int) -> int:
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def run(program: list[Instr]) -> list[int]:
    stack: list[int] = []
    calls: list[int] = []
    pc = 0
    steps = 0
    size = len(program)

    while pc != size:
        if steps >= _STEP_LIMIT:
            raise ValueError("step limit exceeded")
        steps += 1

        ins = program[pc]
        if len(stack) < _required(ins):
            raise ValueError(f"stack underflow at {pc}")

        next_pc = pc + 1
        match ins:
            case Push(n):
                stack.append(n)
            case Pop():
                stack.pop()
            case Add():
                b = stack.pop()
                stack[-1] += b
            case Sub():
                b = stack.pop()
                stack[-1] -= b
            case Mul():
                b = stack.pop()
                stack[-1] *= b
            case Div() | Mod():
                b = stack.pop()
                a = stack.pop()
                if b == 0:
                    raise ValueError(f"division by zero at {pc}")
                q = _trunc_div(a, b)
                stack.append(q if isinstance(ins, Div) else a - q * b)
            case Dup():
                stack.append(stack[-1])
            case Swap():
                stack[-1], stack[-2] = stack[-2], stack[-1]
            case Over():
                stack.append(stack[-2])
            case Jump(t) | JumpIfZero(t) | Call(t):
                taken = True
                if isinstance(ins, JumpIfZero):
                    taken = stack.pop() == 0
                if not 0 <= t <= size:
                    raise ValueError(f"bad jump target {t} at {pc}")
                if isinstance(ins, Call):
                    calls.append(pc + 1)
                if taken:
                    next_pc = t
            case Ret():
                if not calls:
                    raise ValueError(f"return without call at {pc}")
                next_pc = calls.pop()
            case Halt():
                return stack
            case _:
                raise TypeError(f"unknown instruction: {ins!r}")
        pc = next_pc

    return stack


def _error(program: list[Instr]) -> str:
    try:
        run(program)
    except ValueError as e:
        return str(e)
    return "no error"


if __name__ == "__main__":
    assert run([]) == []
    assert run([Push(6), Push(7), Mul(), Push(2), Sub()]) == [40]
    assert run([
        Push(0), Push(10), Dup(), JumpIfZero(11), Swap(), Over(), Add(),
        Swap(), Push(1), Sub(), Jump(2), Pop(),
    ]) == [55]
    assert run([Push(-7), Push(2), Div()]) == [-3]
    assert run([Push(-7), Push(2), Mod()]) == [-1]
    assert run([Push(7), Push(-2), Mod()]) == [1]
    assert run([Call(2), Halt(), Push(5), Ret()]) == [5]
    assert _error([Push(1), Push(0), Div()]) == "division by zero at 2"
    assert _error([Push(1), Add()]) == "stack underflow at 1"
    assert _error([Push(1), JumpIfZero(9)]) == "bad jump target 9 at 1"
    assert _error([Jump(-1)]) == "bad jump target -1 at 0"
    assert _error([Ret()]) == "return without call at 0"
    assert _error([Jump(0)]) == "step limit exceeded"
    assert len(run([Push(1)] * 100000)) == 100000
    assert _error([Push(1)] * 100001) == "step limit exceeded"
    print("ok")
