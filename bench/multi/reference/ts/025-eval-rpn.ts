export function eval_rpn(expr: string): number {
  const tokens = expr.split(" ").filter((t) => t !== "");
  if (tokens.length === 0) throw new Error("empty expression");
  const stack: number[] = [];
  for (const t of tokens) {
    if (t === "+" || t === "-" || t === "*" || t === "/") {
      if (stack.length < 2) throw new Error("stack underflow");
      const b = stack.pop()!;
      const a = stack.pop()!;
      if (t === "+") stack.push(a + b);
      else if (t === "-") stack.push(a - b);
      else if (t === "*") stack.push(a * b);
      else {
        if (b === 0) throw new Error("division by zero");
        stack.push(Math.trunc(a / b));
      }
    } else if (/^[+-]?[0-9]+$/.test(t)) {
      stack.push(Number(t));
    } else {
      throw new Error(`invalid token: ${t}`);
    }
  }
  if (stack.length !== 1) throw new Error("leftover values");
  return stack[0];
}
