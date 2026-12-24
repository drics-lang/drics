import assert from "node:assert";

export function histogram(values: number[], width: number): Map<number, number> {
  assert(width > 0);
  const out = new Map<number, number>();
  for (const v of values) {
    const b = Math.floor(v / width) * width;
    out.set(b, (out.get(b) ?? 0) + 1);
  }
  return out;
}
