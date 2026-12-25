import assert from "node:assert";

export function gray_code(n: number): number[] {
  assert(n >= 0 && n <= 16);
  const out: number[] = [];
  for (let i = 0; i < 1 << n; i++) out.push(i ^ (i >> 1));
  return out;
}
