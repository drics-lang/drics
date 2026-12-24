from dataclasses import dataclass


@dataclass
class Push:
    n: int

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
class Ret:
    pass

@dataclass
class Halt:
    pass

Instr = Push | Pop | Add | Sub | Mul | Div | Mod | Dup | Swap | Over | Jump | JumpIfZero | Call | Ret | Halt


def run(program: list[Instr]) -> list[int]:
    st, calls, pc, steps, n = [], [], 0, 0, len(program)
    while pc != n:
        if steps >= 100000:
            raise ValueError("step limit exceeded")
        steps += 1
        ins = program[pc]
        need = 1 if isinstance(ins, (Pop, Dup, JumpIfZero)) else 2 if isinstance(ins, (Add, Sub, Mul, Div, Mod, Swap, Over)) else 0
        if len(st) < need:
            raise ValueError(f"stack underflow at {pc}")
        nxt = pc + 1
        if isinstance(ins, Push):
            st.append(ins.n)
        elif isinstance(ins, Pop):
            st.pop()
        elif isinstance(ins, (Add, Sub, Mul, Div, Mod)):
            b, a = st.pop(), st.pop()
            if isinstance(ins, Add):
                st.append(a + b)
            elif isinstance(ins, Sub):
                st.append(a - b)
            elif isinstance(ins, Mul):
                st.append(a * b)
            else:
                if b == 0:
                    raise ValueError(f"division by zero at {pc}")
                q = abs(a) // abs(b)
                q = q if (a >= 0) == (b >= 0) else -q
                st.append(q if isinstance(ins, Div) else a - b * q)
        elif isinstance(ins, Dup):
            st.append(st[-1])
        elif isinstance(ins, Over):
            st.append(st[-2])
        elif isinstance(ins, Swap):
            st[-1], st[-2] = st[-2], st[-1]
        elif isinstance(ins, (Jump, JumpIfZero, Call)):
            v = st.pop() if isinstance(ins, JumpIfZero) else None
            if not 0 <= ins.target <= n:
                raise ValueError(f"bad jump target {ins.target} at {pc}")
            if isinstance(ins, Jump) or v == 0:
                nxt = ins.target
            elif isinstance(ins, Call):
                calls.append(pc + 1)
                nxt = ins.target
        elif isinstance(ins, Ret):
            if not calls:
                raise ValueError(f"return without call at {pc}")
            nxt = calls.pop()
        elif isinstance(ins, Halt):
            break
        pc = nxt
    return st
