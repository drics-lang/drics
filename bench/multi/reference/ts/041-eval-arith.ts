type Token = { text: string; pos: number };
type Node = { num: number } | { neg: Node } | { op: string; left: Node; right: Node };

export function eval_arith(src: string): number {
  for (let i = 0; i < src.length; i++) {
    if (!/[0-9 +\-*\/%()]/.test(src[i])) throw new Error(`unexpected character '${src[i]}' at ${i}`);
  }
  const tokens: Token[] = [];
  for (let i = 0; i < src.length; ) {
    if (src[i] === " ") { i++; continue; }
    if (/[0-9]/.test(src[i])) {
      let j = i;
      while (j < src.length && /[0-9]/.test(src[j])) j++;
      tokens.push({ text: src.slice(i, j), pos: i });
      i = j;
    } else {
      tokens.push({ text: src[i], pos: i });
      i++;
    }
  }
  let k = 0;
  const peek = () => tokens[k]?.text;

  function expr(): Node {
    let left = term();
    while (peek() === "+" || peek() === "-") {
      const op = tokens[k++].text;
      left = { op, left, right: term() };
    }
    return left;
  }
  function term(): Node {
    let left = unary();
    while (peek() === "*" || peek() === "/" || peek() === "%") {
      const op = tokens[k++].text;
      left = { op, left, right: unary() };
    }
    return left;
  }
  function unary(): Node {
    if (k >= tokens.length) throw new Error("unexpected end of input");
    const t = tokens[k];
    if (t.text === "-") { k++; return { neg: unary() }; }
    if (t.text === "(") {
      k++;
      const e = expr();
      if (k >= tokens.length) throw new Error("unexpected end of input");
      if (tokens[k].text !== ")") throw new Error(`expected ')' at ${tokens[k].pos}`);
      k++;
      return e;
    }
    if (/^[0-9]/.test(t.text)) { k++; return { num: Number(t.text) }; }
    throw new Error(`expected a number at ${t.pos}`);
  }

  const tree = expr();
  if (k < tokens.length) throw new Error(`unexpected token at ${tokens[k].pos}`);

  function evaluate(n: Node): number {
    if ("num" in n) return n.num;
    if ("neg" in n) return -evaluate(n.neg);
    const a = evaluate(n.left), b = evaluate(n.right);
    switch (n.op) {
      case "+": return a + b;
      case "-": return a - b;
      case "*": return a * b;
    }
    if (b === 0) throw new Error("division by zero");
    return n.op === "/" ? Math.trunc(a / b) : a % b;
  }
  return evaluate(tree) + 0;
}
