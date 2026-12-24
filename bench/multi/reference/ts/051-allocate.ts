import assert from "node:assert";

export function allocate(total: number, weights: number[]): number[] {
  assert(total >= 0);
  assert(weights.every((w) => w >= 0));
  const W = weights.reduce((a, b) => a + b, 0);
  assert(W > 0);
  const q = Math.floor(total / W);
  const r = total % W;
  // total * w = q * W * w + r * w, so the floor is q * w + floor(r * w / W) and the remainder (r * w) % W.
  const parts = weights.map((w) => q * w + Math.floor((r * w) / W));
  const rems = weights.map((w) => (r * w) % W);
  let left = total - parts.reduce((a, b) => a + b, 0);
  const order = weights.map((_, i) => i).sort((a, b) => rems[b] - rems[a] || a - b);
  for (const i of order) {
    if (left === 0) break;
    parts[i]++;
    left--;
  }
  assert(parts.length === weights.length && parts.reduce((a, b) => a + b, 0) === total);
  return parts;
}
