export type Expr =
  | { kind: "Lit"; value: boolean }
  | { kind: "Var"; name: string }
  | { kind: "Not"; inner: Expr }
  | { kind: "And"; left: Expr; right: Expr }
  | { kind: "Or"; left: Expr; right: Expr };

function tokens(src: string): string[] {
  const toks: string[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (c === " ") i++;
    else if ("!&|()".includes(c)) { toks.push(c); i++; }
    else if (c >= "a" && c <= "z") {
      let j = i;
      while (j < src.length && src[j] >= "a" && src[j] <= "z") j++;
      toks.push(src.slice(i, j));
      i = j;
    } else throw new Error(`bad character at ${i}`);
  }
  return toks;
}

export function parse_bool(src: string): Expr {
  const t = tokens(src);
  let pos = 0;
  const syntax = () => new Error("syntax error");
  const or = (): Expr => {
    let e = and();
    while (t[pos] === "|") { pos++; e = { kind: "Or", left: e, right: and() }; }
    return e;
  };
  const and = (): Expr => {
    let e = not();
    while (t[pos] === "&") { pos++; e = { kind: "And", left: e, right: not() }; }
    return e;
  };
  const not = (): Expr => {
    const tok = t[pos];
    if (tok === undefined || tok === "&" || tok === "|" || tok === ")") throw syntax();
    pos++;
    if (tok === "!") return { kind: "Not", inner: not() };
    if (tok === "(") {
      const e = or();
      if (t[pos] !== ")") throw syntax();
      pos++;
      return e;
    }
    if (tok === "true") return { kind: "Lit", value: true };
    if (tok === "false") return { kind: "Lit", value: false };
    return { kind: "Var", name: tok };
  };
  const e = or();
  if (pos !== t.length) throw syntax();
  return e;
}

export function eval_bool(e: Expr, env: Map<string, boolean>): boolean {
  switch (e.kind) {
    case "Lit": return e.value;
    case "Var": {
      const v = env.get(e.name);
      if (v === undefined) throw new Error(`unbound ${e.name}`);
      return v;
    }
    case "Not": return !eval_bool(e.inner, env);
    case "And": return eval_bool(e.left, env) && eval_bool(e.right, env);
    case "Or": return eval_bool(e.left, env) || eval_bool(e.right, env);
  }
}

function vars(e: Expr, out: Set<string>): void {
  if (e.kind === "Var") out.add(e.name);
  else if (e.kind === "Not") vars(e.inner, out);
  else if (e.kind === "And" || e.kind === "Or") { vars(e.left, out); vars(e.right, out); }
}

export function truth_table(src: string): string[] {
  const e = parse_bool(src);
  const s = new Set<string>();
  vars(e, s);
  const names = [...s].sort();
  const n = names.length;
  const rows: string[] = [];
  for (let k = 0; k < 1 << n; k++) {
    const env = new Map<string, boolean>();
    const cells: string[] = [];
    names.forEach((name, i) => {
      const bit = (k >> (n - 1 - i)) & 1;
      env.set(name, bit === 1);
      cells.push(String(bit));
    });
    cells.push(eval_bool(e, env) ? "1" : "0");
    rows.push(cells.join(" "));
  }
  return rows;
}
