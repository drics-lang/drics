export type Expr =
  | { kind: "Num"; n: number }
  | { kind: "Var"; name: string }
  | { kind: "Add"; left: Expr; right: Expr }
  | { kind: "Sub"; left: Expr; right: Expr }
  | { kind: "Mul"; left: Expr; right: Expr }
  | { kind: "Div"; left: Expr; right: Expr }
  | { kind: "Let"; name: string; value: Expr; body: Expr };

function ev(e: Expr, env: Map<string, number>): number {
  switch (e.kind) {
    case "Num": return e.n;
    case "Var": {
      const v = env.get(e.name);
      if (v === undefined) throw new Error(`unbound variable: ${e.name}`);
      return v;
    }
    case "Let": {
      const v = ev(e.value, env);
      const inner = new Map(env);
      inner.set(e.name, v);
      return ev(e.body, inner);
    }
    default: {
      const a = ev(e.left, env), b = ev(e.right, env);
      if (e.kind === "Add") return a + b;
      if (e.kind === "Sub") return a - b;
      if (e.kind === "Mul") return a * b;
      if (b === 0) throw new Error("division by zero");
      return Math.trunc(a / b);
    }
  }
}

export function eval_expr(e: Expr): number {
  return ev(e, new Map());
}
