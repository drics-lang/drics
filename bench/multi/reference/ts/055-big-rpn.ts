export function rpn_big(src: string): string {
  const stack: bigint[] = [];
  const tokens = src.split(/\s+/).filter((t) => t !== "");
  tokens.forEach((tok, i) => {
    if (/^-?[0-9]+$/.test(tok)) {
      stack.push(BigInt(tok));
    } else if (tok === "+" || tok === "-" || tok === "*") {
      if (stack.length < 2) throw new Error(`token ${i + 1}: stack underflow`);
      const b = stack.pop()!, a = stack.pop()!;
      stack.push(tok === "+" ? a + b : tok === "-" ? a - b : a * b);
    } else {
      throw new Error(`token ${i + 1}: bad token: ${tok}`);
    }
  });
  if (stack.length === 0) throw new Error("empty expression");
  if (stack.length > 1) throw new Error(`leftover values: ${stack.length}`);
  return stack[0].toString();
}
