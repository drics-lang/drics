import assert from "node:assert";

export interface Chain {
  cost: number;
  order: string;
}

function check(dims: number[]): void {
  assert(dims.length >= 2 && dims.length <= 27 && dims.every((d) => d >= 1));
}

export function chain_order(dims: number[]): Chain {
  check(dims);
  const n = dims.length - 1;
  const best = Array.from({ length: n }, () => new Array<number>(n).fill(0));
  const split = Array.from({ length: n }, () => new Array<number>(n).fill(0));
  for (let len = 2; len <= n; len++) {
    for (let i = 0; i + len - 1 < n; i++) {
      const j = i + len - 1;
      let b = Infinity;
      for (let k = i; k < j; k++) {
        const c = best[i][k] + best[k + 1][j] + dims[i] * dims[k + 1] * dims[j + 1];
        if (c < b) { b = c; split[i][j] = k; }
      }
      best[i][j] = b;
    }
  }
  const show = (i: number, j: number): string =>
    i === j ? String.fromCharCode(65 + i) : "(" + show(i, split[i][j]) + show(split[i][j] + 1, j) + ")";
  return { cost: best[0][n - 1], order: show(0, n - 1) };
}

export function chain_cost(dims: number[], order: string): number {
  check(dims);
  const n = dims.length - 1;
  let pos = 0, next = 0;
  const bad = () => new Error("bad order");
  // returns [first, last, cost]
  const parse = (): [number, number, number] => {
    if (pos >= order.length) throw bad();
    const ch = order[pos];
    if (ch === "(") {
      pos++;
      const a = parse();
      const b = parse();
      if (order[pos] !== ")") throw bad();
      pos++;
      return [a[0], b[1], a[2] + b[2] + dims[a[0]] * dims[a[1] + 1] * dims[b[1] + 1]];
    }
    if (next < n && ch === String.fromCharCode(65 + next)) {
      pos++;
      next++;
      return [next - 1, next - 1, 0];
    }
    throw bad();
  };
  const r = parse();
  if (pos !== order.length || next !== n) throw bad();
  return r[2];
}
