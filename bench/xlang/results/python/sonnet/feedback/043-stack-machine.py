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


def run(program: list[Instr]) -> list[int]:  # raises ValueError on error
    stack: list[int] = []
    calls: list[int] = []
    pc = 0
    steps = 0
    size = len(program)

    while pc != size:
        if steps == _STEP_LIMIT:
            raise ValueError("step limit exceeded")
        steps += 1

        ins = program[pc]
        kind = type(ins)

        if kind in (Pop, Dup, JumpIfZero):
            needed = 1
        elif kind in (Add, Sub, Mul, Div, Mod, Swap, Over):
            needed = 2
        else:
            needed = 0
        if len(stack) < needed:
            raise ValueError(f"stack underflow at {pc}")

        next_pc = pc + 1

        if kind is Push:
            stack.append(ins.n)
        elif kind is Pop:
            stack.pop()
        elif kind is Dup:
            stack.append(stack[-1])
        elif kind is Over:
            stack.append(stack[-2])
        elif kind is Swap:
            stack[-1], stack[-2] = stack[-2], stack[-1]
        elif kind in (Jump, JumpIfZero, Call):
            jump = True
            if kind is JumpIfZero:
                jump = stack.pop() == 0
            target = ins.target
            if not 0 <= target <= size:
                raise ValueError(f"bad jump target {target} at {pc}")
            if kind is Call:
                calls.append(next_pc)
            if jump:
                next_pc = target
        elif kind is Ret:
            if not calls:
                raise ValueError(f"return without call at {pc}")
            next_pc = calls.pop()
        elif kind is Halt:
            break
        else:
            b = stack.pop()
            a = stack.pop()
            if kind is Add:
                stack.append(a + b)
            elif kind is Sub:
                stack.append(a - b)
            elif kind is Mul:
                stack.append(a * b)
            else:
                if b == 0:
                    raise ValueError(f"division by zero at {pc}")
                quotient = abs(a) // abs(b)
                if (a < 0) != (b < 0):
                    quotient = -quotient
                stack.append(quotient if kind is Div else a - b * quotient)

        pc = next_pc

    return stack
