import assert from "node:assert";

export function minstd(seed: number, count: number): number[] {
  assert(seed >= 1 && seed < 2147483647 && count >= 0);
  const out: number[] = [];
  let state = seed;
  for (let i = 0; i < count; i++) {
    state = (state * 48271) % 2147483647;
    out.push(state);
  }
  return out;
}
