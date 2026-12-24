from dataclasses import dataclass


@dataclass
class Load:
    reg: str
    val: int


@dataclass
class Move:
    dst: str
    src: str


@dataclass
class Add:
    dst: str
    src: str


@dataclass
class Sub:
    dst: str
    src: str


@dataclass
class Mul:
    dst: str
    src: str


@dataclass
class Jump:
    target: int


@dataclass
class JumpZero:
    reg: str
    target: int


@dataclass
class Out:
    reg: str


@dataclass
class Halt:
    pass


Instr = Load | Move | Add | Sub | Mul | Jump | JumpZero | Out | Halt

ARITY = {"load": 2, "move": 2, "add": 2, "sub": 2, "mul": 2, "jump": 1, "jz": 2, "out": 1, "halt": 0}
KINDS = {"load": "rn", "move": "rr", "add": "rr", "sub": "rr", "mul": "rr", "jump": "l", "jz": "rl", "out": "r", "halt": ""}


def _good_label(name):
    return name != "" and "a" <= name[0] <= "z" and all("a" <= c <= "z" or "0" <= c <= "9" or c == "_" for c in name)


def _split(line):
    k = line.find(";")
    if k >= 0:
        line = line[:k]
    words = [w for w in line.split(" ") if w != ""]
    label = None
    if words and words[0].endswith(":"):
        label = words[0][:-1]
        words = words[1:]
    return label, words


def _good_num(w):
    body = w[1:] if w.startswith("-") else w
    return 1 <= len(body) <= 9 and all("0" <= c <= "9" for c in body)


def assemble(src: str) -> list[Instr]:
    lines = src.split("\n")
    labels = {}
    count = 0
    for line in lines:
        label, words = _split(line)
        if label is not None and _good_label(label) and label not in labels:
            labels[label] = count
        if words:
            count += 1
    seen = set()
    prog = []
    for n, line in enumerate(lines, 1):
        label, words = _split(line)
        if label is not None:
            if not _good_label(label):
                raise ValueError(f"line {n}: bad label {label}")
            if label in seen:
                raise ValueError(f"line {n}: duplicate label {label}")
            seen.add(label)
        if not words:
            continue
        name, ops = words[0], words[1:]
        if name not in ARITY:
            raise ValueError(f"line {n}: unknown instruction {name}")
        if len(ops) != ARITY[name]:
            raise ValueError(f"line {n}: wrong operand count")
        vals = []
        for kind, w in zip(KINDS[name], ops):
            if kind == "r":
                if len(w) != 1 or not ("a" <= w <= "h"):
                    raise ValueError(f"line {n}: bad register {w}")
                vals.append(w)
            elif kind == "n":
                if not _good_num(w):
                    raise ValueError(f"line {n}: bad number {w}")
                vals.append(int(w))
            else:
                if w not in labels:
                    raise ValueError(f"line {n}: unknown label {w}")
                vals.append(labels[w])
        ctor = {"load": Load, "move": Move, "add": Add, "sub": Sub, "mul": Mul, "jump": Jump,
                "jz": JumpZero, "out": Out, "halt": Halt}[name]
        prog.append(ctor(*vals))
    return prog


LIMIT = 10 ** 9


def run_program(prog: list[Instr], limit: int) -> list[int]:
    regs = {r: 0 for r in "abcdefgh"}
    out = []
    pc = 0
    steps = 0
    while pc != len(prog):
        if steps == limit:
            raise ValueError("step limit exceeded")
        steps += 1
        ins = prog[pc]
        nxt = pc + 1

        def put(r, v):
            if abs(v) > LIMIT:
                raise ValueError(f"overflow at {pc}")
            regs[r] = v

        if isinstance(ins, Load):
            put(ins.reg, ins.val)
        elif isinstance(ins, Move):
            put(ins.dst, regs[ins.src])
        elif isinstance(ins, Add):
            put(ins.dst, regs[ins.dst] + regs[ins.src])
        elif isinstance(ins, Sub):
            put(ins.dst, regs[ins.dst] - regs[ins.src])
        elif isinstance(ins, Mul):
            put(ins.dst, regs[ins.dst] * regs[ins.src])
        elif isinstance(ins, Jump) or isinstance(ins, JumpZero) and regs[ins.reg] == 0:
            if ins.target < 0 or ins.target > len(prog):
                raise ValueError(f"bad jump at {pc}")
            nxt = ins.target
        elif isinstance(ins, Out):
            out.append(regs[ins.reg])
        elif isinstance(ins, Halt):
            break
        pc = nxt
    return out


def assemble_and_run(src: str, limit: int) -> list[int]:
    return run_program(assemble(src), limit)
