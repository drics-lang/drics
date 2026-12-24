export type Ty =
  | { kind: "TInt" }
  | { kind: "TBool" }
  | { kind: "TFun"; arg: Ty; result: Ty };

export type Term =
  | { kind: "Lit"; n: number }
  | { kind: "BoolLit"; b: boolean }
  | { kind: "Var"; name: string }
  | { kind: "Add"; left: Term; right: Term }
  | { kind: "Eq"; left: Term; right: Term }
  | { kind: "If"; cond: Term; then: Term; orelse: Term }
  | { kind: "Lam"; param: string; ty: Ty; body: Term }
  | { kind: "App"; fn: Term; arg: Term }
  | { kind: "Let"; name: string; value: Term; body: Term };

const INT: Ty = { kind: "TInt" };
const BOOL: Ty = { kind: "TBool" };

function show(t: Ty): string {
  if (t.kind === "TInt") return "Int";
  if (t.kind === "TBool") return "Bool";
  const left = t.arg.kind === "TFun" ? `(${show(t.arg)})` : show(t.arg);
  return `${left} -> ${show(t.result)}`;
}

function same(a: Ty, b: Ty): boolean {
  if (a.kind === "TFun" && b.kind === "TFun") return same(a.arg, b.arg) && same(a.result, b.result);
  return a.kind === b.kind;
}

type Env = { name: string; ty: Ty; next: Env } | null;

function lookup(env: Env, name: string): Ty | null {
  for (let e = env; e; e = e.next) if (e.name === name) return e.ty;
  return null;
}

function check(t: Term, env: Env): Ty {
  switch (t.kind) {
    case "Lit": return INT;
    case "BoolLit": return BOOL;
    case "Var": {
      const ty = lookup(env, t.name);
      if (!ty) throw new Error(`unbound variable: ${t.name}`);
      return ty;
    }
    case "Add": {
      const a = check(t.left, env), b = check(t.right, env);
      if (a.kind !== "TInt") throw new Error(`Add expects Int, got ${show(a)}`);
      if (b.kind !== "TInt") throw new Error(`Add expects Int, got ${show(b)}`);
      return INT;
    }
    case "Eq": {
      const a = check(t.left, env), b = check(t.right, env);
      if (!same(a, b)) throw new Error(`Eq operands differ: ${show(a)} vs ${show(b)}`);
      if (a.kind === "TFun") throw new Error(`Eq cannot compare functions: ${show(a)}`);
      return BOOL;
    }
    case "If": {
      const c = check(t.cond, env), x = check(t.then, env), y = check(t.orelse, env);
      if (c.kind !== "TBool") throw new Error(`If condition must be Bool, got ${show(c)}`);
      if (!same(x, y)) throw new Error(`If branches differ: ${show(x)} vs ${show(y)}`);
      return x;
    }
    case "Lam":
      return { kind: "TFun", arg: t.ty, result: check(t.body, { name: t.param, ty: t.ty, next: env }) };
    case "App": {
      const f = check(t.fn, env), a = check(t.arg, env);
      if (f.kind !== "TFun") throw new Error(`cannot apply a value of type ${show(f)}`);
      if (!same(f.arg, a)) throw new Error(`argument mismatch: expected ${show(f.arg)}, got ${show(a)}`);
      return f.result;
    }
    case "Let": {
      const v = check(t.value, env);
      return check(t.body, { name: t.name, ty: v, next: env });
    }
  }
}

export function type_of(t: Term): string {
  return show(check(t, null));
}
