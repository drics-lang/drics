import assert from "node:assert";

export function apply_n(f: (a: number) => number, x: number, n: number): number {
  assert(n >= 0);
  let v = x;
  for (let i = 0; i < n; i++) v = f(v);
  return v;
}
