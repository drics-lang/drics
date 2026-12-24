import assert from "node:assert";

export function digit_sum(n: number): number {
  let total = 0;
  for (const c of String(Math.abs(n))) total += Number(c);
  assert(total >= 0);
  return total;
}
