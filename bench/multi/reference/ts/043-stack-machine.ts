export type Instr =
  | { kind: "Push"; n: number }
  | { kind: "Pop" }
  | { kind: "Add" }
  | { kind: "Sub" }
  | { kind: "Mul" }
  | { kind: "Div" }
  | { kind: "Mod" }
  | { kind: "Dup" }
  | { kind: "Swap" }
  | { kind: "Over" }
  | { kind: "Jump"; target: number }
  | { kind: "JumpIfZero"; target: number }
  | { kind: "Call"; target: number }
  | { kind: "Ret" }
  | { kind: "Halt" };

const NEEDS: Record<string, number> = {
  Pop: 1, Dup: 1, JumpIfZero: 1, Add: 2, Sub: 2, Mul: 2, Div: 2, Mod: 2, Swap: 2, Over: 2,
};

export function run(program: Instr[]): number[] {
  const stack: number[] = [];
  const calls: number[] = [];
  let pc = 0;
  let steps = 0;
  const checkTarget = (t: number) => {
    if (t < 0 || t > program.length) throw new Error(`bad jump target ${t} at ${pc}`);
  };
  while (pc !== program.length) {
    if (steps === 100000) throw new Error("step limit exceeded");
    steps++;
    const ins = program[pc];
    if (stack.length < (NEEDS[ins.kind] ?? 0)) throw new Error(`stack underflow at ${pc}`);
    let next = pc + 1;
    switch (ins.kind) {
      case "Push": stack.push(ins.n); break;
      case "Pop": stack.pop(); break;
      case "Dup": stack.push(stack[stack.length - 1]); break;
      case "Over": stack.push(stack[stack.length - 2]); break;
      case "Swap": {
        const b = stack.pop()!, a = stack.pop()!;
        stack.push(b, a);
        break;
      }
      case "Add": case "Sub": case "Mul": case "Div": case "Mod": {
        const b = stack.pop()!, a = stack.pop()!;
        if (ins.kind === "Add") stack.push(a + b);
        else if (ins.kind === "Sub") stack.push(a - b);
        else if (ins.kind === "Mul") stack.push(a * b);
        else {
          if (b === 0) throw new Error(`division by zero at ${pc}`);
          stack.push(ins.kind === "Div" ? Math.trunc(a / b) : a % b);
        }
        break;
      }
      case "Jump": checkTarget(ins.target); next = ins.target; break;
      case "JumpIfZero": {
        const v = stack.pop()!;
        checkTarget(ins.target);
        if (v === 0) next = ins.target;
        break;
      }
      case "Call": checkTarget(ins.target); calls.push(pc + 1); next = ins.target; break;
      case "Ret":
        if (calls.length === 0) throw new Error(`return without call at ${pc}`);
        next = calls.pop()!;
        break;
      case "Halt": return stack;
    }
    pc = next;
  }
  return stack;
}
