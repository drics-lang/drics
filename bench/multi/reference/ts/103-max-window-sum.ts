import assert from "node:assert";

export function max_window_sum(xs: number[], k: number): number | null {
  assert(k >= 1);
  if (xs.length < k) return null;
  let s = 0;
  for (let i = 0; i < k; i++) s += xs[i];
  let best = s;
  for (let i = k; i < xs.length; i++) {
    s += xs[i] - xs[i - k];
    if (s > best) best = s;
  }
  return best;
}
