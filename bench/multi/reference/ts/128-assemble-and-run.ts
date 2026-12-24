export type Instr =
  | { kind: "Load"; reg: string; val: number }
  | { kind: "Move"; dst: string; src: string }
  | { kind: "Add"; dst: string; src: string }
  | { kind: "Sub"; dst: string; src: string }
  | { kind: "Mul"; dst: string; src: string }
  | { kind: "Jump"; target: number }
  | { kind: "JumpZero"; reg: string; target: number }
  | { kind: "Out"; reg: string }
  | { kind: "Halt" };

const KINDS: Record<string, string> = {
  load: "rn", move: "rr", add: "rr", sub: "rr", mul: "rr", jump: "l", jz: "rl", out: "r", halt: "",
};

function splitLine(line: string): { label: string | null; words: string[] } {
  const k = line.indexOf(";");
  const code = k >= 0 ? line.slice(0, k) : line;
  const words = code.split(" ").filter((w) => w !== "");
  if (words.length > 0 && words[0].endsWith(":")) {
    return { label: words[0].slice(0, -1), words: words.slice(1) };
  }
  return { label: null, words };
}

const isLower = (c: string) => c >= "a" && c <= "z";
const isDigit = (c: string) => c >= "0" && c <= "9";

function goodLabel(name: string): boolean {
  if (name === "" || !isLower(name[0])) return false;
  for (const c of name) if (!(isLower(c) || isDigit(c) || c === "_")) return false;
  return true;
}

function goodNumber(w: string): boolean {
  const body = w.startsWith("-") ? w.slice(1) : w;
  if (body.length < 1 || body.length > 9) return false;
  for (const c of body) if (!isDigit(c)) return false;
  return true;
}

export function assemble(src: string): Instr[] {
  const lines = src.split("\n");
  const labels = new Map<string, number>();
  let count = 0;
  for (const line of lines) {
    const { label, words } = splitLine(line);
    if (label !== null && goodLabel(label) && !labels.has(label)) labels.set(label, count);
    if (words.length > 0) count++;
  }
  const seen = new Set<string>();
  const prog: Instr[] = [];
  lines.forEach((line, i) => {
    const n = i + 1;
    const { label, words } = splitLine(line);
    if (label !== null) {
      if (!goodLabel(label)) throw new Error(`line ${n}: bad label ${label}`);
      if (seen.has(label)) throw new Error(`line ${n}: duplicate label ${label}`);
      seen.add(label);
    }
    if (words.length === 0) return;
    const name = words[0];
    const ops = words.slice(1);
    if (!Object.hasOwn(KINDS, name)) throw new Error(`line ${n}: unknown instruction ${name}`);
    const kinds = KINDS[name];
    if (ops.length !== kinds.length) throw new Error(`line ${n}: wrong operand count`);
    const regs: string[] = [];
    const nums: number[] = [];
    ops.forEach((w, k) => {
      const kind = kinds[k];
      if (kind === "r") {
        if (w.length !== 1 || w < "a" || w > "h") throw new Error(`line ${n}: bad register ${w}`);
        regs.push(w);
      } else if (kind === "n") {
        if (!goodNumber(w)) throw new Error(`line ${n}: bad number ${w}`);
        const v = Number(w);
        nums.push(v === 0 ? 0 : v);
      } else {
        const t = labels.get(w);
        if (t === undefined) throw new Error(`line ${n}: unknown label ${w}`);
        nums.push(t);
      }
    });
    switch (name) {
      case "load": prog.push({ kind: "Load", reg: regs[0], val: nums[0] }); break;
      case "move": prog.push({ kind: "Move", dst: regs[0], src: regs[1] }); break;
      case "add": prog.push({ kind: "Add", dst: regs[0], src: regs[1] }); break;
      case "sub": prog.push({ kind: "Sub", dst: regs[0], src: regs[1] }); break;
      case "mul": prog.push({ kind: "Mul", dst: regs[0], src: regs[1] }); break;
      case "jump": prog.push({ kind: "Jump", target: nums[0] }); break;
      case "jz": prog.push({ kind: "JumpZero", reg: regs[0], target: nums[0] }); break;
      case "out": prog.push({ kind: "Out", reg: regs[0] }); break;
      default: prog.push({ kind: "Halt" });
    }
  });
  return prog;
}

const BOUND = 1_000_000_000;

export function run_program(prog: Instr[], limit: number): number[] {
  const regs = new Map<string, number>();
  for (const r of "abcdefgh") regs.set(r, 0);
  const get = (r: string) => regs.get(r)!;
  const out: number[] = [];
  const n = prog.length;
  let pc = 0;
  let steps = 0;
  while (pc !== n) {
    if (steps === limit) throw new Error("step limit exceeded");
    steps++;
    const ins = prog[pc];
    let next = pc + 1;
    const put = (r: string, v: number) => {
      if (v < -BOUND || v > BOUND) throw new Error(`overflow at ${pc}`);
      regs.set(r, v === 0 ? 0 : v);
    };
    switch (ins.kind) {
      case "Load": put(ins.reg, ins.val); break;
      case "Move": put(ins.dst, get(ins.src)); break;
      case "Add": put(ins.dst, get(ins.dst) + get(ins.src)); break;
      case "Sub": put(ins.dst, get(ins.dst) - get(ins.src)); break;
      case "Mul": put(ins.dst, get(ins.dst) * get(ins.src)); break;
      case "Jump":
        if (ins.target < 0 || ins.target > n) throw new Error(`bad jump at ${pc}`);
        next = ins.target;
        break;
      case "JumpZero":
        if (get(ins.reg) === 0) {
          if (ins.target < 0 || ins.target > n) throw new Error(`bad jump at ${pc}`);
          next = ins.target;
        }
        break;
      case "Out": out.push(get(ins.reg)); break;
      case "Halt": return out;
    }
    pc = next;
  }
  return out;
}

export function assemble_and_run(src: string, limit: number): number[] {
  return run_program(assemble(src), limit);
}
