export type Sexp =
  | { kind: "Atom"; name: string }
  | { kind: "Num"; value: number }
  | { kind: "Items"; items: Sexp[] };

function tokenize(src: string): string[] {
  const toks: string[] = [];
  let cur = "";
  for (const c of src) {
    if (c === " " || c === "\t" || c === "\n" || c === "(" || c === ")") {
      if (cur !== "") { toks.push(cur); cur = ""; }
      if (c === "(" || c === ")") toks.push(c);
    } else cur += c;
  }
  if (cur !== "") toks.push(cur);
  return toks;
}

function isNumber(w: string): boolean {
  const body = w.startsWith("-") ? w.slice(1) : w;
  if (body === "") return false;
  for (const c of body) if (c < "0" || c > "9") return false;
  return true;
}

export function parse_sexp(src: string): Sexp {
  const toks = tokenize(src);
  if (toks.length === 0) throw new Error("empty input");
  let pos = 0;
  const expr = (): Sexp => {
    if (pos >= toks.length) throw new Error("unclosed (");
    const t = toks[pos++];
    if (t === ")") throw new Error("unexpected )");
    if (t === "(") {
      const items: Sexp[] = [];
      for (;;) {
        if (pos >= toks.length) throw new Error("unclosed (");
        if (toks[pos] === ")") { pos++; return { kind: "Items", items }; }
        items.push(expr());
      }
    }
    if (isNumber(t)) {
      const v = Number(t);
      return { kind: "Num", value: v === 0 ? 0 : v };
    }
    return { kind: "Atom", name: t };
  };
  const e = expr();
  if (pos !== toks.length) throw new Error("trailing input");
  return e;
}

const ARITH = new Set(["+", "*", "-", "/", "<", "="]);

export function eval_sexp(e: Sexp, env: Map<string, number>): number {
  if (e.kind === "Num") return e.value;
  if (e.kind === "Atom") {
    const v = env.get(e.name);
    if (v === undefined) throw new Error(`unbound ${e.name}`);
    return v;
  }
  if (e.items.length === 0) throw new Error("empty list");
  const head = e.items[0];
  if (head.kind !== "Atom") throw new Error("bad operator");
  const op = head.name;
  const args = e.items.slice(1);
  if (op === "let") {
    const binds = args[0];
    if (args.length !== 2 || binds.kind !== "Items") throw new Error("bad let");
    for (const b of binds.items) {
      if (b.kind !== "Items" || b.items.length !== 2 || b.items[0].kind !== "Atom") throw new Error("bad let");
    }
    const local = new Map(env);
    for (const b of binds.items) {
      const pair = (b as { kind: "Items"; items: Sexp[] }).items;
      const name = (pair[0] as { kind: "Atom"; name: string }).name;
      local.set(name, eval_sexp(pair[1], local));
    }
    return eval_sexp(args[1], local);
  }
  if (op === "if") {
    if (args.length !== 3) throw new Error("bad arity for if");
    return eval_sexp(eval_sexp(args[0], env) !== 0 ? args[1] : args[2], env);
  }
  if (!ARITH.has(op)) throw new Error(`unknown operator ${op}`);
  if ((op === "-" && args.length < 1) || ((op === "/" || op === "<" || op === "=") && args.length !== 2)) {
    throw new Error(`bad arity for ${op}`);
  }
  const vals = args.map((a) => eval_sexp(a, env));
  let r: number;
  switch (op) {
    case "+": r = vals.reduce((a, b) => a + b, 0); break;
    case "*": r = vals.reduce((a, b) => a * b, 1); break;
    case "-": r = vals.length === 1 ? -vals[0] : vals.slice(1).reduce((a, b) => a - b, vals[0]); break;
    case "/":
      if (vals[1] === 0) throw new Error("division by zero");
      r = Math.trunc(vals[0] / vals[1]);
      break;
    case "<": r = vals[0] < vals[1] ? 1 : 0; break;
    default: r = vals[0] === vals[1] ? 1 : 0;
  }
  return r === 0 ? 0 : r;
}

export function run_lisp(src: string): number {
  return eval_sexp(parse_sexp(src), new Map());
}
